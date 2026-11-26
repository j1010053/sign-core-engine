"""Check shipped evidence, strict video decode, subtitles, audio and local links."""
from pathlib import Path
import hashlib
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import wave
from PIL import Image

HERE=Path(__file__).resolve().parent
BUILD=HERE/'build'


def main():
    reports={name:json.loads((BUILD/f'{name}.json').read_text(encoding='utf-8')) for name in ['verification','semantic-audit','video-verification']}
    digest=hashlib.sha256((HERE/'luma.lang').read_bytes()).hexdigest()
    assert all(r['source_sha256']==digest for r in reports.values())
    assert reports['verification']['full'] and reports['verification']['status']=='passed'
    assert reports['semantic-audit']['status']=='passed'
    video=reports['video-verification']
    assert hashlib.sha256((BUILD/video['path']).read_bytes()).hexdigest()==video['sha256']
    assert len(reports['verification']['checks'])==943
    assert sum(x.get('expected_failure',False) for x in reports['verification']['checks'])==12
    cues=(BUILD/'luma-demo.zh-TW.srt').read_text(encoding='utf-8').strip().split('\n\n')
    def seconds(value):
        h,m,s,ms=map(int,re.split('[:,]',value));return h*3600+m*60+s+ms/1000
    timings=[]
    for i,cue in enumerate(cues,1):
        seq,time,*lines=cue.splitlines();assert int(seq)==i and lines
        start,end=map(seconds,time.split(' --> '));assert 0<=start<end<=video['duration_seconds']
        if timings:assert start>=timings[-1][1]
        timings.append((start,end))
    assert len(cues)==28
    audio=[]
    for clip in json.loads((BUILD/'narration.json').read_text(encoding='utf-8')):
        # Clips are intermediate outputs; when present, validate them as well.
        path=BUILD/'audio'/Path(clip['path']).name
        if not path.exists():continue
        with wave.open(str(path),'rb') as wav:
            assert wav.getsampwidth()==2
            raw=wav.readframes(wav.getnframes())
            samples=list(struct.unpack('<'+'h'*(len(raw)//2),raw))
            peak=max(abs(s) for s in samples)
            rms=math.sqrt(sum(s*s for s in samples)/len(samples))
            assert peak>1000 and rms>100,(path,peak,rms)
            audio.append({'file':path.name,'seconds':wav.getnframes()/wav.getframerate(),'peak':peak,'rms':round(rms,1)})
    ffmpeg=os.environ.get('FFMPEG') or shutil.which('ffmpeg')
    if not ffmpeg:
        sys.path.insert(0,str(HERE.parents[2]/'.demo-tools'))
        import imageio_ffmpeg
        ffmpeg=imageio_ffmpeg.get_ffmpeg_exe()
    decoded=subprocess.run([ffmpeg,'-hide_banner','-v','error','-xerror','-err_detect','explode','-i',str(BUILD/video['path']),'-f','null','-'],capture_output=True)
    assert decoded.returncode==0 and not decoded.stderr,decoded.stderr
    qa=BUILD/'frames'/'decoded';qa.mkdir(parents=True,exist_ok=True)
    pictures=[]
    for i,(start,end) in enumerate(timings[::2]):
        dest=qa/f'{i+1:02}.png'
        subprocess.run([ffmpeg,'-y','-v','error','-ss',str((start+end)/2),'-i',str(BUILD/video['path']),'-frames:v','1',str(dest)],check=True)
        with Image.open(dest) as pic:
            assert pic.size==(1280,720)
            pictures.append(pic.convert('RGB').resize((320,180)))
    sheet=Image.new('RGB',(1280,720),'#0b191e')
    for i,pic in enumerate(pictures):sheet.paste(pic,((i%4)*320,(i//4)*180))
    sheet.save(BUILD/'video-contact-sheet.jpg',quality=94)
    with Image.open(qa/'01.png') as first:first.save(BUILD/'poster.jpg',quality=95)
    links=[]
    for doc in HERE.glob('*.md'):
        for url in re.findall(r'\]\(([^)]+)\)',doc.read_text(encoding='utf-8')):
            if re.match(r'\w+://',url):continue
            path=url.split('#')[0]
            if path:
                assert (doc.parent/path).exists(),(doc.name,path)
                links.append(f'{doc.name}: {path}')
    result={'status':'passed','source_sha256':digest,'video_sha256':video['sha256'],'strict_full_video_decode':'passed','subtitle_cues':len(cues),'non_silent_narration_clips':len(audio),'decoded_scenes':len(pictures),'local_links_checked':len(links),'audio':audio}
    (BUILD/'delivery-audit.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps({k:v for k,v in result.items() if k!='audio'}))


if __name__=='__main__':main()
