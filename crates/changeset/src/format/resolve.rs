//! Selectors and authoring-operation resolution.
//! Debug: set `CONLANG_LOG=changeset::format::resolve=debug` in the host.

use crate::edit::access::case_at;
use crate::edit::model::{Anchor, DetachedNode, NodeUpdate, PrimitiveEdit};
use crate::edit::{detached_at, ensure_target};
use crate::format::address::{resolve_anchor, resolve_selector};
use crate::format::codec::{
    parse_case_branch_block, parse_insert_block, parse_phon_insert_block, parse_phon_root_block,
    update_for,
};
use crate::format::locks::verify_base_and_locks_with_packages;
use crate::format::model::Adoption;
use crate::format::model::{
    DonorSpec, ReplayError, ResolvedCall, ResolvedChangeSet, ResolvedStatement,
    UnresolvedChangeSet, UnresolvedOperation,
};
use crate::format::statement::apply_statement_structural_with_packages;
use crate::rewrite::DonorScope;
use conlang_language::{
    Language, LanguageDocument, LibraryCatalog, LibrarySpec, NodeKind, ResolvedPackages,
};

impl UnresolvedChangeSet {
    /// 不提供任何 donor 內容的解析(絕大多數呼叫端)。宣告了 donor 的 `.chg` 走這條路
    /// 會在驗證時明確失敗,而非默默把宣告當空氣。
    pub fn resolve(
        &self,
        base: &LanguageDocument,
        libraries: &LibrarySpec,
    ) -> Result<ResolvedChangeSet, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::resolve", "resolve");
        self.resolve_with(base, libraries, &DonorSpec::default())
    }

    /// 帶 donor 內容的解析(P63 §8.2)。
    ///
    /// **另開一個入口而非給 `resolve` 加參數**:`resolve` 全庫有數十個呼叫點,加參數
    /// 等於為了一個少數路徑改動全部。這與 rebase 不動 `lib.rs` 驗證路徑是同一個原則
    /// ——既有契約字面不動,新能力另闢一條。
    pub fn resolve_with(
        &self,
        base: &LanguageDocument,
        libraries: &LibrarySpec,
        donors: &DonorSpec,
    ) -> Result<ResolvedChangeSet, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::resolve", "resolve_with");
        let catalog =
            LibraryCatalog::embedded().map_err(|error| ReplayError::Library(error.to_string()))?;
        let packages = catalog
            .resolve_legacy(libraries)
            .map_err(|error| ReplayError::Library(error.to_string()))?;
        self.resolve_with_packages(base, &packages, donors)
    }

    pub fn resolve_packages(
        &self,
        base: &LanguageDocument,
        packages: &ResolvedPackages,
    ) -> Result<ResolvedChangeSet, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::resolve", "resolve_packages");
        self.resolve_with_packages(base, packages, &DonorSpec::default())
    }

    pub fn resolve_with_packages(
        &self,
        base: &LanguageDocument,
        packages: &ResolvedPackages,
        donors: &DonorSpec,
    ) -> Result<ResolvedChangeSet, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::resolve", "resolve_with_packages");
        // 宣告的 donor 必須拿得到內容。比照 library 鎖:檔案宣告 vs 實際提供,
        // 對不上就硬錯——不得默默略過,那會讓引用條目在後面才以難懂的方式失敗。
        for donor in &self.donors {
            if donors.get(&donor.node).is_none() {
                return Err(ReplayError::UnknownDonor {
                    alias: donor.alias.clone(),
                    node: donor.node.clone(),
                });
            }
        }
        verify_base_and_locks_with_packages(
            base,
            packages,
            &self.base_source,
            &self.base_identities,
            &self.libraries,
            self.package_aliases.as_deref(),
        )?;
        // 別名 → 內容。宣告(別名 → node-id)在 prelude,內容(node-id → 文件)由參數
        // 注入;這裡把兩張表接起來,展開層就只認別名。
        let mut scope = DonorScope::new();
        for donor in &self.donors {
            let document = donors
                .get(&donor.node)
                .expect("donor content is verified above");
            scope.insert(donor.alias.as_str(), document);
        }
        let functions = crate::function::load_functions_from_resolved(packages)?;
        let mut working = base.fork(self.namespace.clone())?;
        let mut resolved = Vec::new();
        let mut calls = Vec::new();
        for statement in &self.statements {
            let mut edits = Vec::new();
            for operation in &statement.operations {
                // 語句歸屬**只有這裡知道**——`resolve_operation` 底下約 20 處建構
                // `Selector` 的地方都拿不到 ordinal。故在此單點補上句號,而不是把
                // ordinal 灌進每個建構點(《修補11》§3.3)。
                let operation_edits = (|| {
                    if let UnresolvedOperation::Call {
                        name,
                        positional,
                        named,
                        block,
                    } = operation
                    {
                        if functions.contains(name) {
                            if block.is_some() {
                                return Err(crate::function_model::FunctionError::UnexpectedBlock {
                                    name: name.clone(),
                                }
                                .into());
                            }
                            // **靜態形狀先看,不先求值**:產出候選的 function 不能寫進
                            // `.chg`(選擇不可重現,P26),而那與 base 無關。先求值的話,
                            // body 裡因狀態而起的錯(guard 不成立、參數約束不符)會先
                            // 冒出來蓋掉真正的問題——那些錯分類為 `Conflict`,rebase
                            // 就會叫人去解一個「換什麼 base 都解不掉」的衝突。
                            if matches!(
                                functions.get(name).map(|definition| &definition.body),
                                Ok(crate::function::FunctionBody::Choose(_))
                            ) {
                                return Err(crate::function_model::FunctionError::CandidatesRequireSelection {
                                    function: name.clone(),
                                }
                                .into());
                            }
                            let invocation = crate::function_model::FunctionCall {
                                name: name.clone(),
                                positional: positional.clone(),
                                named: named.clone(),
                            };
                            return match crate::function::evaluate_function_with_packages(
                                &functions,
                                &invocation,
                                &working,
                                packages,
                            )? {
                                crate::function::FunctionEvaluation::Executed(execution) => {
                                    Ok((execution.edits, execution.trace))
                                }
                                crate::function::FunctionEvaluation::Candidates(_) => {
                                    unreachable!("`choose:` 已在上面攔下")
                                }
                            };
                        }
                    }
                    resolve_operation(operation, &working, &scope).map(|edits| (edits, Vec::new()))
                })()
                .map_err(|error| match error {
                    ReplayError::Selector(message) => ReplayError::StatementSelector {
                        ordinal: statement.ordinal,
                        message,
                    },
                    // function 求值也要說得出**是哪一句**——沒有這一步,
                    // 「guard 在新 base 上不成立」這類衝突就定位不到語句。
                    ReplayError::Function {
                        ordinal: None,
                        source,
                    } => ReplayError::Function {
                        ordinal: Some(statement.ordinal),
                        source,
                    },
                    other => other,
                })?;
                let (operation_edits, trace) = operation_edits;
                calls.extend(trace.into_iter().map(|step| ResolvedCall {
                    statement: statement.ordinal,
                    stack: step.stack,
                    call: step.call,
                }));
                edits.extend(operation_edits);
            }
            let (candidate, _) = apply_statement_structural_with_packages(
                &working,
                statement.ordinal,
                &edits,
                packages,
            )?;
            working = candidate;
            resolved.push(ResolvedStatement {
                ordinal: statement.ordinal,
                edits,
            });
        }
        Ok(ResolvedChangeSet {
            schema: self.schema.clone(),
            namespace: self.namespace.clone(),
            base_source: self.base_source.clone(),
            base_identities: self.base_identities.clone(),
            libraries: self.libraries.clone(),
            package_aliases: self.package_aliases.clone(),
            donors: self.donors.clone(),
            statements: resolved,
            calls,
        })
    }
}

pub(crate) fn resolve_operation(
    operation: &UnresolvedOperation,
    document: &LanguageDocument,
    donors: &DonorScope<'_>,
) -> Result<Vec<PrimitiveEdit>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::resolve", "resolve_operation");
    match operation {
        UnresolvedOperation::Update {
            selector,
            field,
            value,
        } => {
            let node = resolve_selector(selector, document)?;
            Ok(vec![PrimitiveEdit::Update {
                change: update_for(&node, field, value)?,
                node,
            }])
        }
        UnresolvedOperation::UpdateBlock {
            selector,
            field,
            block,
        } => {
            let node = resolve_selector(selector, document)?;
            if !matches!(node.expected, NodeKind::Rule | NodeKind::FeatureRule)
                || field != "phon_block"
            {
                return Err(ReplayError::Selector(format!(
                    "block update `{field}` is supported only on a phon rule's `phon_block`"
                )));
            }
            Ok(vec![PrimitiveEdit::Update {
                node,
                change: NodeUpdate::PhonBlockRoot(parse_phon_root_block(block)?),
            }])
        }
        UnresolvedOperation::Delete(selector) => Ok(vec![PrimitiveEdit::Delete {
            node: resolve_selector(selector, document)?,
        }]),
        UnresolvedOperation::Move {
            node,
            parent,
            anchor,
        } => Ok(vec![PrimitiveEdit::Move {
            node: resolve_selector(node, document)?,
            new_parent: resolve_selector(parent, document)?,
            anchor: resolve_anchor(anchor, document)?,
        }]),
        UnresolvedOperation::InsertSign {
            parent,
            anchor,
            source,
        } => {
            let language = Language::parse(source)
                .map_err(|error| ReplayError::Parse(format!("insert .lang: {error}")))?;
            if language.signs.len() != 1
                || !language.traits.is_empty()
                || !language.paradigms.is_empty()
                || !language.dsl_decls.is_empty()
                || !language.distribution.is_empty()
            {
                return Err(ReplayError::Parse(
                    "insert sign fragment must contain exactly one sign".to_owned(),
                ));
            }
            Ok(vec![PrimitiveEdit::Insert {
                parent: resolve_selector(parent, document)?,
                anchor: resolve_anchor(anchor, document)?,
                subtree: DetachedNode::Sign(language.signs[0].clone()),
            }])
        }
        UnresolvedOperation::InsertBlock {
            target,
            anchor,
            block,
        } => {
            let parent = resolve_selector(target, document)?;
            let anchor = resolve_anchor(anchor, document)?;
            // A Case target takes case-branch blocks (parsed in the target
            // case's context); any other target takes node/item fragments. Both
            // fan out to one `Insert` per payload, sharing parent/anchor, so the
            // statement validates only its final state.
            let mut payloads = if parent.expected == NodeKind::Case {
                let entry = ensure_target(document, &parent)
                    .map_err(|error| ReplayError::Selector(error.to_string()))?;
                let case = case_at(document.language(), &entry.address).ok_or_else(|| {
                    ReplayError::Selector("target is not a resolvable case".to_owned())
                })?;
                parse_case_branch_block(block, case)?
            } else if matches!(
                parent.expected,
                NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode
            ) {
                let entry = ensure_target(document, &parent)
                    .map_err(|error| ReplayError::Selector(error.to_string()))?;
                let head = block
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .map(str::trim)
                    .unwrap_or("");
                if head.starts_with("else ") || head.starts_with("then ") {
                    parse_insert_block(block)?
                } else {
                    parse_phon_insert_block(block, document, entry)?
                }
            } else {
                parse_insert_block(block)?
            };
            // Repeated inserts at `start` or `after X` would otherwise reverse
            // a multi-payload block. Commit them in reverse so the final
            // Language order remains the authored block order.
            if matches!(anchor, Anchor::Start | Anchor::After(_)) {
                payloads.reverse();
            }
            Ok(payloads
                .into_iter()
                .map(|subtree| PrimitiveEdit::Insert {
                    parent: parent.clone(),
                    anchor: anchor.clone(),
                    subtree,
                })
                .collect())
        }
        UnresolvedOperation::Call {
            name,
            positional,
            named,
            block,
        } => crate::call::lower(
            &crate::call::Call {
                name,
                positional: positional.as_deref(),
                named,
                block: block.as_deref(),
            },
            document,
            donors,
        ),
        UnresolvedOperation::Clone { source, name } => {
            let reference = resolve_selector(source, document)?;
            let entry = ensure_target(document, &reference)
                .map_err(|error| ReplayError::Selector(error.to_string()))?;
            let detached = detached_at(document.language(), entry)
                .map_err(|error| ReplayError::Selector(error.to_string()))?;
            let mut sign = match detached {
                DetachedNode::Sign(sign) => sign,
                other => {
                    return Err(ReplayError::Selector(format!(
                        "clone supports only signs, not {:?}",
                        other.kind()
                    )))
                }
            };
            // The Insert primitive reassigns a fresh SignId, RuleIds and stable
            // NodeIds, so the clone is a new entity; only the name is authored.
            sign.name = name.clone();
            Ok(vec![PrimitiveEdit::Insert {
                parent: document.root_ref(),
                anchor: Anchor::End,
                subtree: DetachedNode::Sign(sign),
            }])
        }
    }
}

impl UnresolvedChangeSet {
    /// **這份 changeset 借入了哪些 sign、各自來自哪個 donor**(docs/06 §3.2 的來源派生)。
    ///
    /// 只看**作者原文**——`resolve` 之後 `adopt` 已降階成 Insert,引用結構就沒了。
    /// P56 存在邊上的、rebase 也刻意保留的正是原文,故派生永遠做得到。
    ///
    /// **界線**:連結是「借入當下的名字」。若該 sign 之後在本語言裡被改名,這裡回的
    /// 仍是 donor 那邊的原名——那是對的(它記的是**借用事件**,不是現況)。
    pub fn adoptions(&self) -> Result<Vec<Adoption>, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::resolve", "adoptions");
        let mut adoptions = Vec::new();
        for statement in &self.statements {
            for operation in &statement.operations {
                let UnresolvedOperation::Call {
                    name,
                    positional,
                    named,
                    block,
                } = operation
                else {
                    continue;
                };
                if name != "adopt" {
                    continue;
                }
                // 與降階**共用**同一段目標解析(`crate::call::adopt_targets`)——兩份實作會走鐘,
                // 而走鐘的後果是「跑出來的來源」與「查出來的來源」不一致。
                let (alias, signs) = crate::call::adopt_targets(&crate::call::Call {
                    name,
                    positional: positional.as_deref(),
                    named,
                    block: block.as_deref(),
                })?;
                let donor = self
                    .donors
                    .iter()
                    .find(|donor| donor.alias == alias)
                    .ok_or_else(|| ReplayError::Parse(format!("undeclared donor {alias:?}")))?;
                for sign in signs {
                    adoptions.push(Adoption {
                        donor: donor.clone(),
                        sign,
                    });
                }
            }
        }
        Ok(adoptions)
    }
}
