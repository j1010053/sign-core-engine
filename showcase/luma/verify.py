"""Verify source -> real CLI -> observations -> persisted history; emit video data."""
from pathlib import Path
import argparse
import csv
import hashlib
import itertools
import json
import re
import time
import uuid
from demo import HERE, ROOT, CLI, SAMPLES, utterance, arguments, execute, observe

BUILD = HERE/'build'
REPORT = {'checks': [], 'samples': {}, 'warnings': {}, 'history': {}}


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def check(name, request, expected=None, fields=None, source=None, trace=False, failure=False):
    result = execute(arguments(request, source, trace))
    obs = observe(result.stdout)
    if failure:
        assert result.returncode != 0 and result.stderr.strip(), (name, 'invalid request accepted', obs)
    else:
        assert result.returncode == 0, (name, result.stderr)
        assert obs.get('surface') == expected, (name, expected, obs.get('surface'))
        for key, val in (fields or {}).items():
            assert obs.get(key) == val, (name, key, val, obs.get(key))
    for code in set(re.findall(r'\[Warning ([\w_]+)\]', result.stdout)):
        REPORT['warnings'][code] = REPORT['warnings'].get(code, 0) + 1
    REPORT['checks'].append({'name':name, 'status':'passed', 'expected_failure':failure})
    if trace or failure:
        (BUILD/'transcripts').mkdir(parents=True, exist_ok=True)
        (BUILD/'transcripts'/f'{name}.txt').write_text(
            '$ conlang ' + ' '.join(arguments(request, source, trace)) + '\n\n' + result.stdout + result.stderr, encoding='utf-8')
    return obs


def history():
    project = BUILD/'projects'/f'luma-{uuid.uuid4().hex[:8]}'
    def run(args):
        result = execute(args)
        assert result.returncode == 0, (args, result.stderr)
        return result.stdout
    def export(node, name):
        manifest = json.loads((project/'nodes'/node/'manifest').read_text(encoding='utf-8'))
        hashes = [manifest['globals']] + [entry['object'] for group in ['traits','paradigms','signs'] for entry in manifest.get(group,[])]
        sections = [(project/'objects'/key).read_text(encoding='utf-8') for key in hashes]
        source = '\n'.join(s for s in sections if s)
        assert hashlib.sha256(source.encode()).hexdigest() == manifest['source_sha256']
        path = BUILD/'history'/f'{name}.lang'
        path.parent.mkdir(exist_ok=True)
        path.write_text(source, encoding='utf-8')
        edges = json.loads((project/'nodes'/node/'edges').read_text(encoding='utf-8'))['edges']
        for edge in edges:
            chg = (project/'objects'/edge['changeset']).read_text(encoding='utf-8')
            assert hashlib.sha256(chg.encode()).hexdigest() == edge['changeset']
            (BUILD/'history'/f'{name}.chg').write_text(chg, encoding='utf-8')
        return path, manifest
    def evolve(parent, rule, name, label):
        text = run(['evolve', project, '--node', parent, '--home','Core','--rule',rule,'--label',label])
        node = re.search(r'committed: ([0-9a-f]{64})',text)[1]
        exported, manifest = export(node, name)
        return node, exported, manifest
    text = run(['init',project,'--from',HERE/'luma.lang','--namespace','luma','--name','Luma 露瑪語展示'])
    root = re.search(r'root: ([0-9a-f]{64})',text)[1]
    before = {str(p.relative_to(project)):digest(p) for p in (project/'nodes'/root).iterdir() if p.is_file()}
    root_source, root_manifest = export(root,'ancestral')
    coast, coast_source, coast_manifest = evolve(root,'p => h','coastal','海岸語：p → h')
    modern, modern_source, modern_manifest = evolve(coast,'h => s','modern','現代海岸語：h → s')
    upland, upland_source, upland_manifest = evolve(root,'l => r','upland','山地語：l → r')
    # Reopen from disk through the public app service. This checks stored graph,
    # library locks, object hashes, and identity validity after all branches.
    opened = run(['open',project])
    assert 'nodes: 4' in opened
    assert before == {str(p.relative_to(project)):digest(p) for p in (project/'nodes'/root).iterdir() if p.is_file()}
    # Every stored Sign object stays unchanged: sound change adds a global rule.
    for manifest in (coast_manifest, modern_manifest, upland_manifest):
        assert manifest['signs'] == root_manifest['signs']
    ids = dict(ancestral=root,coastal=coast,modern=modern,upland=upland)
    paths = dict(ancestral=root_source,coastal=coast_source,modern=modern_source,upland=upland_source)
    outputs = {}
    for stage, word in [('ancestral','palu'),('coastal','halu'),('modern','salu'),('upland','paru')]:
        result = check(f'history-{stage}-boat',{'sign':'boat'},word,{'sem.sense.core':'BOAT'},paths[stage],trace=True)
        outputs[stage] = result['surface']
        check(f'history-{stage}-unaffected',{'sign':'child'},'tama',{'sem.sense.core':'CHILD'},paths[stage])
    check('history-coastal-sentence',SAMPLES['past']['request'],'tamara hikake makata',{'sem.role.patient.sense.core':'FISH'},coast_source,trace=True)
    check('history-modern-sentence',SAMPLES['past']['request'],'tamara sikake makata',{'sem.role.patient.sense.core':'FISH'},modern_source)
    check('history-original-again',{'sign':'boat'},'palu',source=root_source)
    for stage,node in ids.items():
        run(['state',project,'--node',node,'--set-time',{'ancestral':'第 0 期','coastal':'第 1 期','modern':'第 2 期','upland':'第 1 期'}[stage], '--set-region','山地' if stage=='upland' else '河岸／海岸'])
    REPORT['history'] = {'project':str(project.relative_to(HERE)), 'nodes':ids,'boat':outputs,'source_sha256':{k:digest(v) for k,v in paths.items()},'ancestor_unchanged':True,'stored_sign_objects_unchanged':True}
    REPORT['checks'].append({'name':'project-reopen-and-ancestor-immutability','status':'passed'})
    print('History: four persisted nodes, two branches, source hash checks passed.',flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--quick',action='store_true')
    parser.add_argument('--history',action='store_true')
    args = parser.parse_args()
    BUILD.mkdir(exist_ok=True)
    started = time.time()
    source_hash = digest(HERE/'luma.lang')
    for name,case in SAMPLES.items():
        obs = check(name,case['request'],case['expected'],case['observations'],trace=True)
        REPORT['samples'][name] = dict(label=case['label'], request=case['request'], observations=obs)
    print(f'Gold examples: {len(SAMPLES)} passed.',flush=True)
    negatives = [
        ('bad-case',{'sign':'child','context':{'syn.case':'abl'}}),
        ('bad-number',{'sign':'child','context':{'syn.number':'dual'}}),
        ('unknown-context',{'sign':'child','context':{'syn.numbre':'pl'}}),
        ('wrong-noun-class',{'sign':'Diminutive','slots':{'head':'eat'}}),
        ('missing-slot',{'sign':'Diminutive'}),
        ('wrong-verb-class',utterance(predicate='sleep')),
        ('pronoun-number-conflict',utterance(actor='speaker',number='pl')),
        ('wrong-recipient',utterance('Transfer',predicate='give',recipient='stone')),
        ('copula-conflict',{'sign':'Predication','slots':{'subject':'inclusive_we','property':'good','copula':'copula_sg'}}),
        ('invalid-polarity',utterance(polarity='uncertain')),
    ]
    missing = utterance(); missing['context'].pop('sem.polarity')
    negatives.append(('missing-required-context',missing))
    conflict = utterance(tense='past'); conflict['context']['syn.tense']='present'
    negatives.append(('contradictory-tense',conflict))
    for name,request in negatives:
        check(name,request,failure=True)
    print(f'Negative cases: {len(negatives)} rejected as required.',flush=True)
    if not args.quick:
        rows = list(csv.DictReader((HERE/'lexicon.tsv').open(encoding='utf-8'), delimiter='\t'))
        for row in rows:
            check('lexeme-'+row['id'],{'sign':row['id']},row['form'],{'sem.sense.core':row['gloss']})
            if row['class'] in ('Human','Noun'):
                for number, suffix in [('sg',''),('pl','ra')]:
                    for case, ending in [('nom',''),('acc','ke'),('gen','no'),('loc','se'),('dat','li'),('ins','to')]:
                        check(f'noun-{row["id"]}-{number}-{case}',{'sign':row['id'],'context':{'syn.number':number,'syn.case':case}},row['form']+suffix+ending,{'syn.syn.number':number,'syn.syn.case':case,'sem.sense.core':row['gloss']})
            if row['class'] in ('Transitive','Intransitive','Ditransitive'):
                for tense, suffix in [('present',''),('past','ta'),('future','lu')]:
                    for aspect, ending in [('simple',''),('progressive','na')]:
                        check(f'verb-{row["id"]}-{tense}-{aspect}',{'sign':row['id'],'context':{'syn.tense':tense,'syn.aspect':aspect}},row['form']+suffix+ending,{'sem.sense.core':row['gloss']})
        print(f'All lexical paradigms passed ({len(REPORT["checks"])} checks so far).',flush=True)
        for number,pnumber,tense,aspect,polarity,force,register in itertools.product(['sg','pl'],['sg','pl'],['present','past','future'],['simple','progressive'],['positive','negative'],['assertion','question'],['neutral','respectful']):
            expected = ('he ' if register=='respectful' else '') + ('tamara' if number=='pl' else 'tama') + ' ' + ('pikarake' if pnumber=='pl' else 'pikake') + ' ' + ('mo ' if polarity=='negative' else '') + 'maka' + {'present':'','past':'ta','future':'lu'}[tense] + ('na' if aspect=='progressive' else '') + (' ka' if force=='question' else '')
            check('matrix-'+ '-'.join([number,pnumber,tense,aspect,polarity,force,register]),utterance(number=number,patient_number=pnumber,tense=tense,aspect=aspect,polarity=polarity,force=force,register=register),expected,{'sem.feature.time':tense,'sem.feature.polarity':polarity,'sem.feature.viewpoint':aspect,'prag.prag.commitment':'asserted' if force=='assertion' else 'unasserted','slot.actor.syn.syn.number':number,'slot.patient.syn.syn.number':pnumber,'slot.patient.syn.syn.case':'acc'})
        print('Clause matrix: all 192 combinations passed.',flush=True)
    if args.history:
        history()
    # Positive -> negative -> positive must not leak mutable occurrence state.
    repeat = check('original-again',SAMPLES['sentence']['request'],SAMPLES['sentence']['expected'])
    assert repeat == REPORT['samples']['sentence']['observations']
    assert digest(HERE/'luma.lang') == source_hash
    REPORT.update(status='passed', full=not args.quick, source_sha256=source_hash, executable_sha256=digest(CLI), elapsed_seconds=round(time.time()-started,2), check_count=len(REPORT['checks']))
    filename = 'quick-verification.json' if args.quick else 'verification.json'
    (BUILD/filename).write_text(json.dumps(REPORT,ensure_ascii=False,indent=2),encoding='utf-8')
    print(f'PASS: {REPORT["check_count"]} checks, {REPORT["elapsed_seconds"]} seconds -> build/{filename}',flush=True)


if __name__ == '__main__':
    main()
