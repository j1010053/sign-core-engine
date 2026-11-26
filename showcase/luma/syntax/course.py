"""Storyboard: exact source excerpts and observed CLI values, never mock results."""
from pathlib import Path
import json

HERE = Path(__file__).resolve().parent


def build_course():
    evidence = json.loads((HERE/'build/evidence.json').read_text(encoding='utf-8'))
    records = evidence['records']

    def code(*names, file='demo.lang'):
        lines = (HERE/file).read_text(encoding='utf-8').splitlines()
        selected = []
        for name in names:
            if isinstance(name, tuple):
                start, end = name
            else:
                start = lines.index(name)
                end = start + 1
                while end < len(lines) and (not lines[end] or lines[end][0].isspace()):
                    end += 1
            segment = [(n+1, lines[n]) for n in range(start, end)]
            while segment and not segment[-1][1]:
                segment.pop()
            if selected and segment[0][0] != selected[-1][0]+1:
                gap = lines[selected[-1][0]:segment[0][0]-1]
                selected.append((None, '…' if any(s.strip() for s in gap) else ''))
            selected.extend(segment)
        return dict(file=file, lines=selected)

    def value(key, field='surface', label=None, color='green'):
        return dict(label=label or field, value=records[key]['observations'][field], color=color,
                    evidence=key, field=field)

    def error(key, fragment):
        assert fragment in records[key]['stderr'], (key, fragment)
        return dict(label='推導失敗 · stderr 摘錄', value=fragment, color='coral',
                    evidence=key, stderr_fragment=fragment)

    def raw(key, fragment, label):
        assert fragment in records[key]['stdout'], (key, fragment)
        return dict(label=label, value=fragment, color='gold', evidence=key, stdout_fragment=fragment)

    def phase(excerpt, record, highlight, rows, note, narration):
        assert len(excerpt['lines']) <= 20, (record, len(excerpt['lines']))
        assert all(any(term in line for _, line in excerpt['lines']) for term in highlight), (record, highlight)
        return dict(code=excerpt, record=record, highlight=highlight, rows=rows, note=note,
                    narration=narration, command=records[record]['command'])

    def scene(title, subtitle, *phases):
        return dict(title=title, subtitle=subtitle, phases=list(phases))

    child = code('sign child:')
    noun = code('trait Noun:', 'trait Human:', 'sign Word:')
    plural = code('sign PluralForm:')
    clause = code('sign Clause:')
    ask = code('sign Ask:')
    copula = code('paradigm Copula:', 'sign Predicate:')
    pair = code('sign Pair:')
    when = code('sign Describe:')
    # The full three declarations are 23 lines. Keep exact phon/application excerpts.
    source_lines = (HERE/'demo.lang').read_text(encoding='utf-8').splitlines()
    small_start = source_lines.index('sign Small:')
    small_phon = source_lines.index('        /{$slot.head}ni/')
    nested = code((small_start, small_start+2), (small_phon-1, small_phon+1),
                  'sign Two:', 'sign TwoSmallBoats:')
    generics = code('trait Box<T>:', 'sign NounBox:', 'sign VerbBox:')
    symbols = code((2, 18))
    phonology = code('sign boat:', 'global trait Phonology:', file='phonology.lang')

    return evidence, [
        scene('用一個 Sign，寫下音形與意義', '01  sign · phon · sem  /  先寫定義，再讓引擎求值',
            phase(child, 'child', ['sign child:', 'phon:', '/tama/'], [
                value('child'), value('child', 'sem.sense.core'),
            ], '縮排形成區塊；斜線包住音形。',
                '先看一個完整的詞條。sign 宣告孩子，phon 區塊用斜線包住音形。'),
            phase(child, 'child', ['sem:', 'senses:', 'core = CHILD'], [
                value('child'), value('child', 'sem.sense.core', color='gold'),
                value('child', 'syn.syn.number'),
            ], '輸出同時保留表層、特徵與語義。',
                '語義區塊記錄它的意思。執行預覽後，右邊就能看到讀音、孩子的語義，以及單數特徵。')),
        scene('只改音形，立即比較結果', '02  編輯 .lang → preview --compare  /  修改效果看得見',
            phase(child, 'child', ['/tama/'], [value('child', label='修改前 · surface'), value('child', 'sem.sense.core')],
                '先保留 demo.lang，另存修改版本。',
                '現在只改一行。把原本的音形另存成新版本，其他定義都保留。'),
            phase(code('sign child:', file='edit-phon.lang'), 'edit_phon', ['/tami/'], [
                value('child', label='修改前 · surface'), value('edit_phon', label='修改後 · surface', color='gold'),
                value('edit_phon', 'sem.sense.core'),
            ], 'compare 使用相同目標、填槽與 context。',
                '重新執行預覽，並比較兩個版本。你會看到，讀音變了，孩子的意思卻還保留著。')),
        scene('用 trait 與填槽，限制可組合的詞', '03  belongs · slots · [Type]  /  類別是可檢查的條件',
            phase(noun, 'word_boat', ['trait Human:', 'belongs Noun', 'head [Noun]'], [
                value('word_boat'), value('word_boat', 'slot.head.sign'),
            ], 'Human 屬於 Noun；head 只接受名詞。',
                'trait 定義共用類別，belongs 建立歸屬。填槽旁的方括號，限制可以放進來的詞。'),
            phase(noun, 'word_invalid', ['head [Noun]', '/{$slot.head}/'], [
                value('word_boat', label='head=boat · 成功'),
                error('word_invalid', 'slot "head" requires [Noun]'),
            ], 'eat 屬於 Verb，不能填入這個名詞槽。',
                '船可以填入名詞槽，動詞吃就會被拒絕。大括號裡的填槽引用，會取出填入的內容。')),
        scene('宣告特徵範圍，再轉送到語義', '04  enum · = · => · $self  /  特徵是有範圍的值',
            phase(plural, 'form_sg', ['number = enum(sg, pl)', 'count = enum(sg, pl)'], [
                value('form_sg', 'syn.syn.number'), value('form_sg', 'sem.feature.count'), value('form_sg'),
            ], 'enum(sg, pl) 宣告單數／複數的允許值。',
                '列舉宣告特徵的允許值。這個構式要求單數或複數，預覽時，由上下文條件提供。'),
            phase(plural, 'form_pl', ['count => $self.syn.number'], [
                value('form_pl', 'syn.syn.number', color='gold'), value('form_pl', 'sem.feature.count', color='gold'),
                value('form_pl', 'slot.head.syn.syn.number'),
            ], '箭頭建立求值規則；$self 指向本次構式。',
                '箭頭把本次構式的數，轉送到語義的數量欄位。裡面原始詞條的單數特徵，仍然保留。')),
        scene('依特徵，選擇真正要說出的形式', '05  realization · case · base  /  同一個構式產生不同詞形',
            phase(plural, 'form_sg', ['phon:', '/{$slot.head}/', 'base:'], [
                value('form_sg', 'syn.syn.number'), value('form_sg'),
            ], '單數走 base，使用原先的音形模板。',
                '音形實現區塊，決定這次的表面形式。單數沒有匹配複數分支，就沿用基本模板。'),
            phase(plural, 'form_pl', ['case [syn.number]:', '[pl]:', '/{$slot.head}ra/'], [
                value('form_pl', 'syn.syn.number', color='gold'), value('form_pl', color='gold'),
                value('form_boat', label='同一規則 · head=boat'),
            ], '符合 pl 時，改用加上 ra 的模板。',
                '複數則會選中這一行，加上複數後綴。換成船的詞根，也能套用同一條詞形規則。')),
        scene('把填槽排成一句話', '06  syn.slots · phon 模板  /  孩子、魚、吃 → 孩子吃魚',
            phase(clause, 'clause_fish', ['actor [Human]', 'patient [Noun]', 'predicate [Verb]'], [
                value('clause_fish', 'slot.actor.sign'), value('clause_fish', 'slot.patient.sign'),
                value('clause_fish', 'slot.predicate.sign'),
            ], '三個具名槽，分別接收三個 Sign。',
                '句子也是一個 Sign。先宣告施事、受事和動詞三個槽，再從命令列填入詞條。'),
            phase(clause, 'clause_fish', ['/{$slot.actor} {$slot.patient}ke {$slot.predicate}/'], [
                value('clause_fish', color='gold'), value('clause_fish', 'slot.patient.syn.syn.case'),
            ], '這一行明寫語序、空格與受格後綴 ke。',
                '音形模板決定主語、受語、動詞的順序，也在受語後面加上受格標記，得到孩子吃魚。')),
        scene('填槽之外，也要寫出誰做了什麼', '07  slot_features · sem.roles  /  表層與語義結構各有定義',
            phase(clause, 'clause_fish', ['slot_features:', 'actor.case = nom', 'patient.case = acc'], [
                value('clause_fish', 'slot.actor.syn.syn.case'), value('clause_fish', 'slot.patient.syn.syn.case'),
            ], '格特徵在這裡設定；ke 由 phon 模板寫出。',
                '填槽特徵，指定了這些詞在句子裡的格。受格特徵和剛才的後綴，各有明確的來源。'),
            phase(clause, 'clause_fish', ['agent = {$slot.actor}', 'theme = {$slot.patient}', 'action = {$slot.predicate}'], [
                value('clause_fish', 'sem.role.agent.sense.core', color='gold'),
                value('clause_fish', 'sem.role.theme.sense.core', color='gold'),
                value('clause_fish', 'sem.role.action.sense.core', color='gold'),
            ], '角色綁定接入填槽的語義，保留事件結構。',
                '語義角色再接入三個詞的意義。結果能分辨孩子是施事，魚是受事，而動作是吃。')),
        scene('讓語用條件影響說法', '08  prag.feature  /  同一個內容，可以陳述，也可以詢問',
            phase(ask, 'assertion', ['force = enum(assertion, question)', '/{$slot.head}/'], [
                value('assertion', 'prag.prag.force'), value('assertion'),
            ], 'prag.force 由 context 指定。',
                '語用區塊，記錄說話時的功能與條件。這個簡化範例，用言語行為特徵，區分陳述和詢問。'),
            phase(ask, 'question', ['case [prag.force]:', '[question]:', '/{$slot.head} ka/'], [
                value('question', 'prag.prag.force', color='gold'), value('question', color='gold'),
            ], '詢問分支加上句尾 ka。',
                '把上下文條件切換成詢問，就會選中問句分支，並加上句尾的問句標記。')),
        scene('用 Paradigm 自動選取繫詞', '09  paradigm · map autofill · $slot  /  複數主語，自動搭配複數成員',
            phase(copula, 'copula_sg', ['number => $slot.subject.syn.number', 'map copula autofill Copula()'], [
                value('copula_sg', 'syn.syn.number'), value('copula_sg', 'slot.copula.sign'), value('copula_sg'),
            ], '$slot.subject 讀取已填入的主語。',
                '箭頭也能讀取填槽的特徵。這裡先取得主語的數，再由自動填槽功能，呼叫繫詞範式。'),
            phase(copula, 'copula_pl', ['case [syn.number]:', '[pl]: copula_pl()', 'base: copula_sg()'], [
                value('copula_pl', 'syn.syn.number', color='gold'),
                value('copula_pl', 'slot.copula.sign', color='gold'), value('copula_pl', color='gold'),
            ], '傳入 children，即選到 copula_pl。',
                '主語改成孩子們，範式便選出複數繫詞。呼叫端只需填主語，不必手動選成員。')),
        scene('把一致性寫成可執行的約束', '10  constraints · equal  /  規則不成立，就拒絕推導',
            phase(pair, 'pair_ok', ['left [Numbered]', 'right [Numbered]', 'equal('], [
                value('pair_ok', 'slot.left.syn.syn.number'), value('pair_ok', 'slot.right.syn.syn.number'), value('pair_ok'),
            ], '這個 Pair 要求左右兩側的數相等。',
                '約束區塊，描述必須滿足的條件。這裡要求兩側的數相等，兩個單數就可以通過。'),
            phase(pair, 'pair_invalid', ['equal('], [
                error('pair_invalid', 'equal constraint conflicts: "sg" != "pl"'),
            ], '退出碼為 1；不會產生不合法的表層。',
                '換成一個單數和一個複數，引擎直接拒絕。展示功能，也要展示錯誤如何被攔下。')),
        scene('用 when 累積多條符合的規則', '11  when · 類別 guard  /  多個成立分支都能提供結果',
            phase(when, 'when_boat', ['animate = no', 'concrete = no'], [
                value('when_boat', 'sem.feature.animate'), value('when_boat', 'sem.feature.concrete'),
            ], '本例的預設值刻意設為 no。',
                '條件規則可以補充特徵。這裡先把兩個欄位設為否，再檢查填入的詞，是否屬於人類。'),
            phase(when, 'when_human', ['$slot.head == [Human]:', 'animate = yes', 'concrete = yes'], [
                value('when_human', 'sem.feature.animate', color='gold'),
                value('when_human', 'sem.feature.concrete', color='gold'),
            ], '兩個 guard 都成立，兩個欄位都變成 yes。',
                '填入孩子時，兩個條件都成立，所以兩個欄位都更新為是。也就是說，多個分支的結果可以累積。')),
        scene('把 Sign 呼叫放進另一個呼叫', '12  Sign application  /  船 → 小船 → 兩艘小船',
            phase(nested, 'small', ['sign Small:', '/{$slot.head}ni/'], [
                value('small'), value('small', 'sem.role.referent.sense.core'),
            ], 'Small 加上 ni，同時保留船的語義角色。',
                '構式可以一層一層組合。先把船放進指小構式，得到小船，同時保留船的語義。'),
            phase(nested, 'nested', ['base: Two(head: Small(head: boat()))'], [
                value('nested', color='gold'), value('nested', 'slot.head.sign'),
            ], '由內向外：boat() → Small(...) → Two(...)。',
                '再把整個小船構式，填進數量構式。畫面上這行巢狀呼叫，就能產生兩艘小船的形式。')),
        scene('讓模板的型別也能帶參數', '13  trait Box<T> · belongs Box<Noun>  /  共用結構，替換填槽限制',
            phase(generics, 'generic_noun', ['trait Box<T>:', 'head [T]', 'belongs Box<Noun>'], [
                value('generic_noun'), value('generic_noun', 'slot.head.sign'),
            ], 'Noun 代入 T，head 就接受名詞。',
                '模板也能帶型別參數。這裡的 T 代表填槽類別，建立名詞版本時，就用名詞類別替換它。'),
            phase(generics, 'generic_verb', ['belongs Box<Verb>'], [
                value('generic_verb'), value('generic_verb', 'slot.head.sign'),
                error('generic_invalid', 'slot "head" requires [Noun]'),
            ], '同一模板能供名詞與動詞版本重用。',
                '代入動詞類別，就能接受動詞；名詞版本仍會拒絕動詞。重用模板，也保留型別檢查。')),
        scene('先宣告符號，再整理符號類別', '14  Symbol · Class  /  音系資料也寫在同一份 .lang',
            phase(symbols, 'boat', ['Symbol a', 'Symbol p'], [
                value('boat', 'phon.phon'), value('boat'),
            ], 'Symbol 宣告可用符號；p、a、l、u 組成 palu。',
                '音系資料也能寫在同一份檔案。先宣告可用的符號，詞條的音形，再由這些符號組成。'),
            phase(symbols, 'boat', ['Class vowel', 'Class consonant'], [
                value('boat', 'phon.phon'), value('boat', 'sem.sense.core'),
            ], 'Class 命名符號集合；不會自動限制音節形狀。',
                '接著，用符號集合把母音和子音分組，方便規則引用。定義集合本身，並不會自動限制音節形狀。')),
        scene('加入全域音形規則，查看實際變化', '15  global trait · phon · p => h  /  本次推導中的音形處理',
            phase(code('sign boat:'), 'boat', ['/palu/'], [
                value('boat', label='原檔 · surface'), value('boat', 'sem.sense.core'),
            ], '另存 phonology.lang，再附加全域規則。',
                '接下來，在副本加入全域音形規則。船的來源音形仍然保留，詞條本身沒有被改寫。'),
            phase(phonology, 'phonology', ['global trait Phonology:', 'p => h'], [
                value('phonology', label='加入規則 · surface', color='gold'),
                value('phonology', 'phon.phon'), value('phonology', 'sem.sense.core'),
            ], '這是 .lang 的共時規則；歷史節點另由 .chg 管理。',
                '推導時，p 會變成 h，船的意思保持不變。這裡展示的是共時音形處理，歷史版本則由變更檔管理。')),
        scene('比較內部語義，追查規則來源', '16  --compare · --trace  /  可執行，也可檢查的語言來源',
            phase(code('sign child:', file='edit-meaning.lang'), 'edit_meaning', ['core = PERSON'], [
                value('edit_meaning'),
                raw('edit_meaning', 'sem.sense.core: "CHILD" → "PERSON"', 'compare · 語義差異'),
            ], '表層相同，也能找出內部語義的改動。',
                '最後，只把孩子的意思改成人。即使表層形式相同，比較模式仍能找出內部語義的差異。'),
            phase(plural, 'form_pl', ['count => $self.syn.number', 'case [syn.number]:'], [
                value('form_pl'),
                raw('form_pl', '讀取 self.Syn.number = pl', 'trace · 規則讀取'),
                raw('form_pl', '分支 1: 符合；來源行 112', 'trace · 命中分支'),
            ], '完整來源、命令與 trace，請見展示目錄。',
                '開啟推導紀錄，還能追到命中的規則和來源行。從編寫、執行到檢查，就是這份語法展示的完整流程。')),
    ]
