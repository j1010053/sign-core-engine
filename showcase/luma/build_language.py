"""Assemble the authored grammar and regular lexical paradigms. Standard library only."""
from pathlib import Path
import csv
import re

HERE = Path(__file__).resolve().parent
CASES = {"nom": "", "acc": "ke", "gen": "no", "loc": "se", "dat": "li", "ins": "to"}
TENSES = {"present": "", "past": "ta", "future": "lu"}
ASPECTS = {"simple": "", "progressive": "na"}


def nominal_realization(form, plural=True):
    lines = ['        realization:', '            case [syn.number, syn.case]:']
    for number in ('pl', 'sg'):
        for case, suffix in CASES.items():
            ending = ('ra' if number == 'pl' and plural else '') + suffix
            lines += [f'                [{number}, {case}]:', f'                    /{form}{ending}/']
    for case, suffix in CASES.items():
        if suffix:
            lines += [f'                [_, {case}]:', f'                    /{form}{suffix}/']
    if plural:
        lines += ['                [pl, _]:', f'                    /{form}ra/']
    lines += ['                base:']
    return '\n'.join(lines) + '\n'


def clause(name, slots, cases, template):
    """Expand the same utterance morphology over several argument frames."""
    lines = [f'sign {name}:', '    belongs LumaUtterance', '    syn:', '        slots:']
    for slot, kind in slots.items():
        lines += [f'            {slot} [Luma{kind}]']
    lines += ['            actor_mark [LumaNumber]', '            tense_mark [LumaTense]', '            aspect_mark [LumaAspect]']
    if 'patient' in slots:
        lines += ['            patient_mark [LumaNumber]']
    # These exponents must be supplied explicitly: slot_features reads the
    # frozen explicit fillers before the engine's autofill stage.
    lines += ['        feature:', '            tense => $slot.tense_mark.syn.tense', '            aspect => $slot.aspect_mark.syn.aspect', '            actor_number => $slot.actor_mark.syn.number']
    if 'patient' in slots:
        lines += ['            patient_number = enum(sg, pl)', '            patient_number => $slot.patient_mark.syn.number']
    lines += ['        slot_features:']
    for slot, case in cases.items():
        number = '$slot.actor_mark.syn.number' if slot == 'actor' else '$slot.patient_mark.syn.number' if slot == 'patient' else 'sg'
        lines += [f'            {slot}.case = {case}', f'            {slot}.number = {number}']
    lines += ['            predicate.tense = $slot.tense_mark.syn.tense', '            predicate.aspect = $slot.aspect_mark.syn.aspect',
              '    sem:', '        senses:', f'            core = {name.upper()}', '        roles:']
    for slot, kind in slots.items():
        lines += [f'            {slot} [Luma{kind}]', f'            {slot} = {{$slot.{slot}}}']
    lines += ['    phon:', f'        /{template}/', '        realization:',
              '            case [sem.polarity, prag.force, prag.register]:']
    for polarity in ('positive', 'negative'):
        for force in ('assertion', 'question'):
            for register in ('neutral', 'respectful'):
                form = template.replace('{$slot.predicate}', 'mo {$slot.predicate}') if polarity == 'negative' else template
                if force == 'question':
                    form += ' ka'
                if register == 'respectful':
                    form = 'he ' + form
                lines += [f'                [{polarity}, {force}, {register}]:', f'                    /{form}/']
    lines += ['                base:']
    return '\n'.join(lines) + '\n'


def lexical(row):
    name, form, kind = row['id'], row['form'], row['class']
    lines = [f"sign {name}:", f"    belongs Luma{kind}", "    sem:", "        senses:",
             f"            core = {row['gloss']}", "    phon:", f"        /{form}/"]
    if kind == 'Numeral':
        lines[2:2] = ['    syn:', '        feature:', f"            number = {'sg' if name == 'one' else 'pl'}"]
    if kind in ("Noun", "Human"):
        lines += nominal_realization(form).splitlines()
    if kind in ('Transitive', 'Intransitive', 'Ditransitive'):
        lines += ["        realization:", "            case [syn.tense, syn.aspect]:"]
        for tense, ts in TENSES.items():
            for aspect, asp in ASPECTS.items():
                lines += [f"                [{tense}, {aspect}]:", f"                    /{form}{ts}{asp}/"]
        for tense, ts in TENSES.items():
            if ts:
                lines += [f"                [{tense}, _]:", f"                    /{form}{ts}/"]
        lines += ["                [_, progressive]:", f"                    /{form}na/", "                base:"]
    return '\n'.join(lines) + '\n'


def build():
    rows = list(csv.DictReader((HERE / 'lexicon.tsv').open(encoding='utf-8'), delimiter='\t'))
    assert len({r['id'] for r in rows}) == len(rows)
    source = (HERE / 'grammar.lang').read_text(encoding='utf-8')
    for name in ['AgentNoun', 'Diminutive', 'Possessive', 'ModifiedNoun', 'CountedNoun', 'Coordination', 'PluralNoun']:
        pattern = rf'(sign {name}:\n.*?    phon:\n        /([^\n]*)/\n)'
        source, count = re.subn(pattern, lambda m: m[1] + nominal_realization(m[2], plural=name not in ['CountedNoun','Coordination']), source, count=1, flags=re.S)
        assert count == 1, name
    source += '\n/* Argument frames with shared tense/aspect and speech-act morphology. */\n\n'
    source += clause('Transitive', {'actor':'Noun', 'patient':'Noun', 'predicate':'Transitive'}, {'actor':'nom', 'patient':'acc'}, '{$slot.actor} {$slot.patient} {$slot.predicate}') + '\n'
    source += clause('Intransitive', {'actor':'Noun', 'predicate':'Intransitive'}, {'actor':'nom'}, '{$slot.actor} {$slot.predicate}') + '\n'
    source += clause('Transfer', {'actor':'Human', 'patient':'Noun', 'recipient':'Human', 'predicate':'Ditransitive'}, {'actor':'nom', 'patient':'acc', 'recipient':'dat'}, '{$slot.actor} {$slot.patient} {$slot.recipient} {$slot.predicate}') + '\n'
    source += clause('Located', {'actor':'Noun', 'location':'Noun', 'predicate':'Intransitive'}, {'actor':'nom', 'location':'loc'}, '{$slot.actor} {$slot.location} {$slot.predicate}') + '\n'
    source += clause('Instrumental', {'actor':'Human', 'patient':'Noun', 'instrument':'Noun', 'predicate':'Transitive'}, {'actor':'nom', 'patient':'acc', 'instrument':'ins'}, '{$slot.actor} {$slot.patient} {$slot.instrument} {$slot.predicate}') + '\n'
    source += '\n/* Lexical realizations generated from lexicon.tsv. */\n\n'
    source += '\n'.join(lexical(r) for r in rows)
    (HERE / 'luma.lang').write_text(source, encoding='utf-8')
    dictionary = ['# Luma 詞典', '', '同音詞以詞類及構式區分。以下是詞根，屈折由規則產生。', '', '| ID | 音形 | 類別 | 中文 |', '|---|---|---|---|']
    dictionary += [f"| {r['id']} | {r['form']} | {r['class']} | {r['zh']} |" for r in rows]
    (HERE / 'DICTIONARY.md').write_text('\n'.join(dictionary) + '\n', encoding='utf-8')
    print(f'Built {len(rows)} lexical roots plus authored constructions.')


if __name__ == '__main__':
    build()
