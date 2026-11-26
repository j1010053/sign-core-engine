"""Run the actual CLI for every example/variant used by the syntax film."""
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
CLI=ROOT/'target'/'debug'/('conlang.exe' if sys.platform=='win32' else 'conlang')
BUILD=HERE/'build'


def sha(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    BUILD.mkdir(exist_ok=True)
    logs=BUILD/'transcripts';logs.mkdir(exist_ok=True)
    source=(HERE/'demo.lang').read_text(encoding='utf-8')
    variants={
        'demo.lang':source,
        'edit-phon.lang':source.replace('/tama/','/tami/',1),
        'edit-meaning.lang':source.replace('core = CHILD','core = PERSON',1),
        'phonology.lang':source+'\nglobal trait Phonology:\n    phon:\n        p => h\n',
    }
    for name,content in variants.items():
        if name!='demo.lang':(HERE/name).write_text(content,encoding='utf-8')
    records={}
    def run(name,sign,expected,slots=None,context=None,file='demo.lang',compare=None,fields=None,reject=False):
        args=['preview',file,'--sign',sign]
        for k,v in (slots or {}).items():args+=['--slot',f'{k}={v}']
        for k,v in (context or {}).items():args+=['--context',f'{k}={v}']
        if compare:args+=['--compare',compare]
        args+=['--trace']
        result=subprocess.run([str(CLI),*args],cwd=HERE,capture_output=True,encoding='utf-8')
        obs={}
        match=re.search(r'^表層: (".*")$',result.stdout,re.M)
        if match:obs['surface']=json.loads(match[1])
        for key,val in re.findall(r'^  ([\w.\-]+) = (".*")$',result.stdout,re.M):obs[key]=json.loads(val)
        if reject:
            assert result.returncode==1 and reject in result.stderr,(name,'wrong rejection',result.returncode,result.stderr)
        else:
            assert result.returncode==0,(name,result.stderr)
            assert obs['surface']==expected,(name,expected,obs)
            for k,v in (fields or {}).items():assert obs.get(k)==v,(name,k,v,obs.get(k))
        warnings=sorted(set(re.findall(r'\[Warning (\w+)\]',result.stdout)))
        # Full stdout/stderr are retained; only explicitly chosen excerpts appear in the film.
        (logs/f'{name}.txt').write_text('$ conlang '+' '.join(args)+'\n\n'+result.stdout+result.stderr,encoding='utf-8')
        records[name]=dict(args=args,command='conlang '+' '.join(args),file=file,observations=obs,exit_code=result.returncode,stderr=result.stderr.strip(),stdout=result.stdout,warnings=warnings,expected_failure=bool(reject))

    run('child','child','tama',fields={'sem.sense.core':'CHILD'})
    run('children','children','tamara',fields={'syn.syn.number':'pl'})
    run('boat','boat','palu',fields={'sem.sense.core':'BOAT'})
    run('edit_phon','child','tami',file='edit-phon.lang',compare='demo.lang',fields={'sem.sense.core':'CHILD'})
    assert '"tama" → "tami"' in records['edit_phon']['stdout']
    run('edit_meaning','child','tama',file='edit-meaning.lang',compare='demo.lang',fields={'sem.sense.core':'PERSON'})
    assert '"CHILD" → "PERSON"' in records['edit_meaning']['stdout']
    run('word_boat','Word','palu',{'head':'boat'})
    run('word_child','Word','tama',{'head':'child'})
    run('word_invalid','Word',None,{'head':'eat'},reject='slot "head" requires [Noun]')
    run('form_sg','PluralForm','tama',{'head':'child'},{'syn.number':'sg'},fields={'sem.feature.count':'sg'})
    run('form_pl','PluralForm','tamara',{'head':'child'},{'syn.number':'pl'},fields={'sem.feature.count':'pl','slot.head.syn.syn.number':'sg'})
    run('form_boat','PluralForm','palura',{'head':'boat'},{'syn.number':'pl'})
    run('form_invalid','PluralForm',None,{'head':'child'},{'syn.number':'dual'},reject='value "dual" is outside enum(sg, pl)')
    run('form_missing','PluralForm',None,{'head':'child'},reject='$self.syn.number has no value')
    run('clause_fish','Clause','tama pikake maka',{'actor':'child','patient':'fish','predicate':'eat'},fields={'sem.role.agent.sense.core':'CHILD','sem.role.theme.sense.core':'FISH','sem.role.action.sense.core':'EAT','slot.patient.syn.syn.case':'acc'})
    run('clause_boat','Clause','tama paluke maka',{'actor':'child','patient':'boat','predicate':'eat'},fields={'sem.role.theme.sense.core':'BOAT'})
    run('assertion','Ask','tama',{'head':'child'},{'prag.force':'assertion'})
    run('question','Ask','tama ka',{'head':'child'},{'prag.force':'question'},fields={'prag.prag.force':'question'})
    run('force_invalid','Ask',None,{'head':'child'},{'prag.force':'command'},reject='value "command" is outside enum(assertion, question)')
    run('copula_sg','Predicate','tama meli i',{'subject':'child'},fields={'slot.copula.sign':'copula_sg','syn.syn.number':'sg'})
    run('copula_pl','Predicate','tamara meli ri',{'subject':'children'},fields={'slot.copula.sign':'copula_pl','syn.syn.number':'pl'})
    run('copula_invalid','Predicate',None,{'subject':'children','copula':'copula_sg'},reject='equal constraint conflicts: "pl" != "sg"')
    run('pair_ok','Pair','tama e pika',{'left':'child','right':'fish'})
    run('pair_invalid','Pair',None,{'left':'child','right':'children'},reject='equal constraint conflicts: "sg" != "pl"')
    run('small','Small','paluni',{'head':'boat'},fields={'sem.role.referent.sense.core':'BOAT'})
    run('nested','TwoSmallBoats','ne paluni',fields={'slot.head.sign':'Small token'})
    run('when_human','Describe','tama',{'head':'child'},fields={'sem.feature.animate':'yes','sem.feature.concrete':'yes'})
    run('when_boat','Describe','palu',{'head':'boat'},fields={'sem.feature.animate':'no','sem.feature.concrete':'no'})
    run('generic_noun','NounBox','palu',{'head':'boat'})
    run('generic_verb','VerbBox','maka',{'head':'eat'})
    run('generic_invalid','NounBox',None,{'head':'eat'},reject='slot "head" requires [Noun]')
    run('phonology','boat','halu',file='phonology.lang',compare='demo.lang',fields={'sem.sense.core':'BOAT','phon.phon':'/palu/'})
    run('phonology_no_match','child','tama',file='phonology.lang',fields={'sem.sense.core':'CHILD'})
    run('child_again','child','tama',fields={'sem.sense.core':'CHILD'})
    assert records['child']['observations']==records['child_again']['observations']
    assert (HERE/'demo.lang').read_text(encoding='utf-8')==source
    report=dict(status='passed',count=len(records),expected_failures=sum(r['expected_failure'] for r in records.values()),sources={n:sha(HERE/n) for n in variants},cli_sha256=sha(CLI),records=records)
    (BUILD/'evidence.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8')
    print(f'PASS: {len(records)} real CLI runs; {report["expected_failures"]} expected rejections; variants and semantic observations verified.')


if __name__=='__main__':main()
