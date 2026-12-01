//! Debug this module with `CONLANG_LOG=language::system::phon=debug`; logs go to the host subscriber.
//! Phon realization and rule execution after full Sign evaluation.
//! Branch rules and final grammar phonology deliberately remain separate passes.

use super::{
    CaseRecord, CompiledSystem, EvaluatedToken, PhonRealization, RealizedPhonInput, SignValue,
    SystemError, UnitRuleRecord,
};
use crate::case_eval::{BranchValue, CaseEvent, CaseHost, PhonHost};
use crate::construction::DerivedToken;
use crate::diagnostic::SourceLocation;
use crate::{Expression, SignItem, TypedCase};
use std::cell::RefCell;

struct PhonCaseHost<'a> {
    system: &'a CompiledSystem,
    token: &'a DerivedToken,
    default: &'a str,
    cases: &'a mut Vec<CaseRecord>,
    nested_rules: &'a mut Vec<UnitRuleRecord>,
    material: &'a RefCell<Option<crate::phon_parts::PhonMaterial>>,
}

impl CaseHost for PhonCaseHost<'_> {
    type Value = String;
    type Error = SystemError;
    fn matches(
        &self,
        case: &TypedCase,
        condition: &crate::CaseCondition,
    ) -> Result<crate::case_eval::CaseMatch, SystemError> {
        crate::synchronic::token_case_matches(self.token, case, condition, &self.system.ontology)
            .map_err(SystemError::InvalidSignExpression)
    }
    fn base(&self) -> Result<String, SystemError> {
        *self.material.borrow_mut() = self.token.phon_material().cloned();
        self.system
            .apply_local_phon_rules(&self.token.rule_sign, self.default.to_owned())
    }
    fn leaf(&mut self, expression: &Expression) -> Result<BranchValue<String>, SystemError> {
        crate::case_eval::phon_leaf(self, expression)
    }
    fn invalid(&self, message: String) -> SystemError {
        SystemError::InvalidSignExpression(message)
    }
    fn record(&mut self, _case: &TypedCase, event: CaseEvent) {
        self.cases.push(event.into());
    }
}

impl PhonHost for PhonCaseHost<'_> {
    fn expand(&self, template: &str) -> Result<String, SystemError> {
        if self.token.resolved_form.is_some()
            || crate::reference::scan_phon_interpolations(template)
                .iter()
                .any(|r| r.part.is_some())
        {
            let material = crate::phon_parts::expand(self.token, template)
                .map_err(crate::construction::CxgError::from)?;
            let text = material.text.clone();
            *self.material.borrow_mut() = Some(material);
            return self
                .system
                .apply_local_phon_rules(&self.token.rule_sign, text);
        }
        let expanded = self.token.expand_phon_template(template)?;
        self.system
            .apply_local_phon_rules(&self.token.rule_sign, expanded)
    }
    fn rules(&self, input: &str, rules: &[&crate::Rule]) -> Result<String, SystemError> {
        self.system.apply_realization_rules(input, rules)
    }
    fn interpolate(&mut self, application: &crate::SignApplication) -> Result<String, SystemError> {
        // `$self` here denotes the finalized deep Sign, avoiding recursive realization.
        let projection_base = SignValue::Applied(self.token.as_phon_projection_base());
        let nested = self.system.apply_sign_application(
            &projection_base,
            application,
            std::slice::from_ref(&self.token.construction),
            self.nested_rules,
            self.cases,
        )?;
        let nested = self.system.evaluated_value_token(nested)?;
        let realization = self.system.realize_phon(&nested)?;
        *self.material.borrow_mut() = realization.material.clone();
        self.cases.extend(realization.cases);
        self.nested_rules.extend(realization.nested_rules);
        Ok(realization.input.into_inner())
    }
}

impl CompiledSystem {
    /// Read a part of an already selected value returned by
    /// `evaluate_sign_expression` or `evaluate_application`. This does not
    /// rerun its selecting case/Paradigm or require a whole phon template.
    pub fn realize_sign_part(
        &self,
        value: &SignValue,
        name: &str,
    ) -> Result<crate::phon_parts::PhonMaterial, SystemError> {
        let evaluated = self.evaluated_value_token(value.clone())?;
        evaluated
            .as_token()
            .phon_part(name)
            .cloned()
            .map_err(crate::construction::CxgError::from)
            .map_err(Into::into)
    }

    /// Realize a selected stored or applied Sign without selecting it again.
    /// Required residual parameters must be bound before phon is requested.
    pub fn realize_sign_value(&self, value: &SignValue) -> Result<PhonRealization, SystemError> {
        let token = self.evaluated_value_token(value.clone())?;
        self.realize_phon(&token)
    }

    fn evaluate_phon_case(
        &self,
        token: &DerivedToken,
        case: &TypedCase,
        default: &str,
        cases: &mut Vec<CaseRecord>,
        nested_rules: &mut Vec<UnitRuleRecord>,
        material: &RefCell<Option<crate::phon_parts::PhonMaterial>>,
    ) -> Result<(String, Option<usize>, SourceLocation), SystemError> {
        let result = crate::case_eval::evaluate(
            case,
            &mut PhonCaseHost {
                system: self,
                token,
                default,
                cases,
                nested_rules,
                material,
            },
        )?;
        Ok((result.value, result.branch, result.source))
    }

    /// 把一個**已求值**的 token 實現為 phon 輸入。
    ///
    /// 參數刻意是 [`EvaluatedToken`] 而非 `DerivedToken`:`apply_construction` 只跑到
    /// 「filler 填進槽」,token rules 與 sign-body `case:` 都還沒跑,而真實管線裡
    /// `realize_phon` **永遠**只拿到 `evaluate_applied_sign` 之後的 token。舊簽名收
    /// `&DerivedToken` 時,`apply_construction(...) + realize_phon(...)` 是一個編譯得過、
    /// 執行不報錯、卻在產品路徑上不存在的組合——guard 若讀 `$self.<由 token rule 算出的
    /// 特徵>` 會讀到空值、靜默掉進 `else`,測試照樣綠燈。改型別讓這個組合寫不出來。
    ///
    /// 取得 [`EvaluatedToken`]:[`Self::evaluate_token`](完整求值但不跑音變)或
    /// [`Self::derive`](一路到表層)。
    pub fn realize_phon(&self, token: &EvaluatedToken) -> Result<PhonRealization, SystemError> {
        conlang_observability::trace_entry!("language::system::phon", "realize_phon");
        let token = &token.0;
        let realization = token.rule_sign.items.iter().find_map(|item| match item {
            SignItem::Realization(realization) => Some(realization),
            _ => None,
        });
        let slot_reads = Vec::new();
        let self_reads = Vec::new();
        let mut cases = Vec::new();
        let mut nested_rules = Vec::new();
        let default = token.phon_form()?;
        let material = RefCell::new(token.phon_material().cloned());
        let mut typed = None;
        if let Some(realization) = realization {
            typed = Some(self.evaluate_phon_case(
                token,
                &realization.expression,
                &default,
                &mut cases,
                &mut nested_rules,
                &material,
            )?);
        }
        let (input, branch, source) = if let Some(result) = typed {
            result
        } else {
            let input = self.apply_local_phon_rules(&token.rule_sign, default)?;
            (input, None, SourceLocation::unknown())
        };
        if !crate::phon_rules::is_pure_input(&input) {
            return Err(SystemError::ImpureRealizedPhon(input));
        }
        let material = material.into_inner();
        if let Some(material) = &material {
            crate::phon_parts::validate_positions(token, material)
                .map_err(crate::construction::CxgError::from)?;
        }
        Ok(PhonRealization {
            input: RealizedPhonInput(input),
            material,
            branch,
            source,
            slot_reads,
            self_reads,
            cases,
            nested_rules,
        })
    }

    /// P93:跑一個 realization 分支自帶的規則。
    ///
    /// **這一趟是循環的**(§2.1):只含域宣告 + 該分支的規則,**不含**文法的全域
    /// 規則——那些是後循環的,由 [`Self::phon_program`] 那一趟在整個 phrase 上跑。
    /// 巢狀構式時,內層的實現形先在這裡定案,再以 filler 身分進入外層;若把全域
    /// 規則也排進來,同一條音變會在每一層各跑一次。
    fn apply_realization_rules(
        &self,
        input: &str,
        rules: &[&crate::Rule],
    ) -> Result<String, SystemError> {
        crate::phon_rules::apply(&self.effective_language.dsl_decls, input, rules).map_err(
            |error| match error {
                crate::phon_rules::RuleError::Compile(message) => SystemError::PhonCompile(message),
                crate::phon_rules::RuleError::Runtime(message) => SystemError::PhonRuntime(message),
            },
        )
    }

    /// A Sign's own phon rules run on its template output, before its
    /// realization branch rules. Like branch rules this pass is cyclic: a
    /// filler's rules are settled before the consumer reads its form.
    fn apply_local_phon_rules(
        &self,
        sign: &crate::SignDef,
        input: String,
    ) -> Result<String, SystemError> {
        let rules = crate::phon_rules::local_rules(sign);
        if rules.is_empty() {
            return Ok(input);
        }
        self.apply_realization_rules(&input, &rules)
    }

    /// The post-cyclic program: grammar-wide rules only. Sign-local rules
    /// already ran in [`Self::realize_phon`], once per Sign layer.
    pub(super) fn phon_program(&self) -> Result<tshiatun_dsl::Program, SystemError> {
        conlang_observability::trace_entry!("language::system::phon", "phon_program");
        tshiatun_dsl::compile(&self.artifacts.grammar.phon_source)
            .map_err(|error| SystemError::PhonCompile(error.to_string()))
    }
}
