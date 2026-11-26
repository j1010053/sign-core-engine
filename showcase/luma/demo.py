"""Readable entry point over the real conlang CLI, not an alternate evaluator."""
from pathlib import Path
import argparse
import json
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
CLI = ROOT / 'target' / 'debug' / ('conlang.exe' if sys.platform == 'win32' else 'conlang')


def utterance(sign='Transitive', *, actor='child', patient='fish', predicate='eat',
              number='sg', patient_number='sg', tense='present', aspect='simple',
              polarity='positive', force='assertion', register='neutral', **extra):
    slots = {'actor': actor, 'predicate': predicate,
             'actor_mark': 'plural' if number == 'pl' else 'singular',
             'tense_mark': tense, 'aspect_mark': aspect}
    if sign in ('Transitive', 'Transfer', 'Instrumental'):
        slots.update(patient=patient, patient_mark='plural' if patient_number == 'pl' else 'singular')
    slots.update(extra)
    return {'sign': sign, 'slots': slots,
            'context': {'sem.polarity': polarity, 'prag.force': force, 'prag.register': register}}


def sample(label, expected, request, **observations):
    return dict(label=label, expected=expected, request=request, observations=observations)


SAMPLES = {
    'word': sample('孩子', 'tama', {'sign':'child'}, **{'sem.sense.core':'CHILD'}),
    'plural': sample('孩子們', 'tamara', {'sign':'child', 'context':{'syn.number':'pl','syn.case':'nom'}}),
    'plural_object': sample('孩子們（受格）', 'tamarake', {'sign':'child', 'context':{'syn.number':'pl','syn.case':'acc'}}),
    'sentence': sample('孩子吃魚。', 'tama pikake maka', utterance(), **{'sem.role.actor.sense.core':'CHILD','sem.role.patient.sense.core':'FISH','sem.role.predicate.sense.core':'EAT'}),
    'past': sample('孩子們吃了魚。', 'tamara pikake makata', utterance(number='pl',tense='past'), **{'slot.actor.syn.syn.number':'pl','slot.patient.syn.syn.case':'acc','sem.feature.time':'past'}),
    'future': sample('孩子將吃魚。', 'tama pikake makalu', utterance(tense='future')),
    'progressive': sample('孩子正在吃魚。', 'tama pikake makana', utterance(aspect='progressive')),
    'negative': sample('孩子不吃魚。', 'tama pikake mo maka', utterance(polarity='negative'), **{'sem.feature.polarity':'negative'}),
    'question': sample('孩子吃魚嗎？', 'tama pikake maka ka', utterance(force='question'), **{'prag.prag.commitment':'unasserted'}),
    'polite': sample('請問，孩子們沒有吃魚嗎？', 'he tamara pikake mo makata ka', utterance(number='pl',tense='past',polarity='negative',force='question',register='respectful')),
    'what': sample('孩子吃什麼？', 'tama kike maka ka', utterance(patient='what',force='question')),
    'who': sample('誰看見魚？', 'ma pikake sima ka', utterance(actor='who',predicate='see',force='question')),
    'sleep': sample('母親睡了。', 'ama nomata', utterance('Intransitive',actor='mother',predicate='sleep',tense='past')),
    'give': sample('母親把魚給了孩子。', 'ama pikake tamali mitata', utterance('Transfer',actor='mother',predicate='give',recipient='child',tense='past'), **{'sem.role.recipient.sense.core':'CHILD','slot.recipient.syn.syn.case':'dat'}),
    'river': sample('孩子在河裡游泳。', 'tama lenase pumi', utterance('Located',predicate='swim',location='river')),
    'tool': sample('父親用石頭造船。', 'apa paluke takuto pata', utterance('Instrumental',actor='father',patient='boat',predicate='make',instrument='stone')),
    'possessive': sample('母親的船', 'amano palu', {'sign':'MothersBoat'}),
    'adjective': sample('新的船', 'nuli palu', {'sign':'ModifiedNoun','slots':{'modifier':'new','head':'boat'}}),
    'small_boat': sample('小船', 'paluni', {'sign':'SmallBoat'}),
    'two_boats': sample('兩艘小船', 'ne paluni', {'sign':'TwoSmallBoats'}, **{'sem.role.referent.role.referent.sense.core':'BOAT','sem.role.quantity.sense.core':'TWO'}),
    'singer': sample('歌者（唱＋施事名詞後綴）', 'selami', {'sign':'Singer'}),
    'coordination': sample('母親和孩子', 'ama e tama', {'sign':'Coordination','slots':{'first':'mother','second':'child'}}),
    'copula_sg': sample('我很好。', 'mi meli i', {'sign':'Predication','slots':{'subject':'speaker','property':'good'}}, **{'slot.copula.sign':'copula_sg'}),
    'copula_pl': sample('我們很好。', 'ni meli ri', {'sign':'Predication','slots':{'subject':'inclusive_we','property':'good'}}, **{'slot.copula.sign':'copula_pl'}),
    'children_small': sample('孩子們很小。', 'tamara niki ri', {'sign':'ChildrenAreSmall'}),
    'report': sample('長者說，我們很好。', 'nalo lo ni meli ri loma', {'sign':'VillageReport'}, **{'sem.role.content.role.referent.sense.core':'SPEAKER_AND_ADDRESSEE'}),
    'command': sample('請喝水。', 'he numake numi', {'sign':'Command','slots':{'patient':'water','predicate':'drink'},'context':{'sem.polarity':'positive','prag.register':'respectful'}}),
    'prohibition': sample('別吃魚。', 'pikake mo maka', {'sign':'Command','slots':{'patient':'fish','predicate':'eat'},'context':{'sem.polarity':'negative','prag.register':'neutral'}}),
}


def arguments(request, source=None, trace=False):
    args = ['preview', str(source or HERE/'luma.lang'), '--sign', request['sign']]
    for key, val in request.get('slots',{}).items():
        args += ['--slot', f'{key}={val}']
    for key, val in request.get('context',{}).items():
        args += ['--context', f'{key}={val}']
    if trace:
        args += ['--trace']
    return args


def execute(args):
    return subprocess.run([str(CLI), *map(str,args)], cwd=ROOT, capture_output=True, encoding='utf-8', errors='strict')


def observe(stdout):
    surface = re.search(r'^表層: (".*")$', stdout, re.M)
    result = {'surface': json.loads(surface[1])} if surface else {}
    for key, value in re.findall(r'^  ([\w.\-]+) = (".*")$', stdout, re.M):
        result[key] = json.loads(value)
    return result


if __name__ == '__main__':
    # Windows redirected Python output otherwise follows the legacy code page,
    # while conlang and the saved evidence use UTF-8 throughout.
    if not sys.stdout.isatty():
        sys.stdout.reconfigure(encoding='utf-8')
        sys.stderr.reconfigure(encoding='utf-8')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('sample', choices=['list', *SAMPLES])
    parser.add_argument('--trace', action='store_true')
    parser.add_argument('--raw', action='store_true')
    parser.add_argument('--source', type=Path, help='Exported historical .lang snapshot')
    options = parser.parse_args()
    if options.sample == 'list':
        for key, case in SAMPLES.items():
            print(f'{key:18} {case["label"]}')
        sys.exit(0)
    case = SAMPLES[options.sample]
    args = arguments(case['request'], options.source, options.trace)
    result = execute(args)
    print(case['label'])
    if options.raw or options.trace or result.returncode:
        print(result.stdout, end='')
        print(result.stderr, end='')
    else:
        print(observe(result.stdout)['surface'])
        print('（正式 CLI 結果；--trace 展開完整記錄，--raw 查看原始輸出）')
    sys.exit(result.returncode)
