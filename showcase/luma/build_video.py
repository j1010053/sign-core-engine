"""Render a narrated explanatory MP4 from verified CLI evidence (Pillow + FFmpeg)."""
from pathlib import Path
import argparse
import hashlib
import json
import math
import os
import shutil
import subprocess
import sys
import wave
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
BUILD = HERE/'build'
W,H,FPS = 1280,720,12
BG='#0b191e'; PANEL='#132b32'; BORDER='#2b454b'; WHITE='#edf3ef'; MUTED='#9fb6b5'
GREEN='#79dcc0'; GOLD='#f0c787'; BLUE='#8bc9ed'; CORAL='#edab97'
FONT=Path('C:/Windows/Fonts/msjh.ttc'); BOLD=Path('C:/Windows/Fonts/msjhbd.ttc'); MONO=Path('C:/Windows/Fonts/consola.ttf')


def font(size,bold=False,mono=False):
    return ImageFont.truetype(str(MONO if mono else BOLD if bold else FONT),size)


def text(draw,xy,value,size=30,fill=WHITE,bold=False,mono=False):
    draw.text(xy,str(value),font=font(size,bold,mono),fill=fill)


def fit(draw,xy,value,width,size=38,fill=WHITE,bold=False,mono=False):
    while draw.textbbox((0,0),value,font=font(size,bold,mono))[2] > width and size>16:
        size-=1
    text(draw,xy,value,size,fill,bold,mono)


def card(draw,box,outline=BORDER):
    draw.rounded_rectangle(box,18,fill=PANEL,outline=outline,width=2)


def wrap(draw,value,width,size):
    lines=[]; line=''
    for char in value:
        if draw.textbbox((0,0),line+char,font=font(size))[2]>width and line:
            lines.append(line); line=char
        else:
            line+=char
    if line: lines.append(line)
    return lines


def scene_specs(report):
    return [
      ('intro','讓一個語言真的運作起來',[
        '這是露瑪語，一個為本專案原創的河岸聚落語言。',
        '接下來的詞形、句子和歷史變化，都由專案的真實引擎產生。']),
      ('inventory','從小詞典，長出一個世界',[
        '露瑪語有五個母音、九個子音，以及七十七個內容詞和代詞詞根。',
        '這些詞涵蓋人物、河流、船、食物與日常動作，可以互相組合。']),
      ('morph','一個詞根，可以有不同形式',[
        '以孩子為例，詞根後加複數標記，再加受格標記，就能表示作為受事的孩子們。',
        '改的是這次使用的詞形，詞根與孩子的意思都保留下來。']),
      ('cases','六個格，說清楚各自的角色',[
        '名詞有六個格。除了主語和受事，也能表達所有者、地點、接受者與工具。',
        '這套後綴可以套用到詞典中的一般名詞。']),
      ('sentence','把詞組成一句話',[
        '露瑪語的基本順序是主語、受語、動詞。這一句是孩子吃魚。',
        '構式把孩子、魚和吃組在一起，並把魚標成受格。']),
      ('tense','改條件，結果跟著改',[
        '同一個構式，可以改成孩子們吃了魚，也可以表達未來或正在進行。',
        '數、時和貌可以組合，無須把每一句話都另存成詞條。']),
      ('stance','同一個事件，不同的說話方式',[
        '加上否定、句尾疑問標記，以及句首的尊敬標記，就能形成不同說法。',
        '引擎也分開記錄肯否、言語行為和語域，讓意義不只是一行文字。']),
      ('meaning','結果可以解釋，也可以追查',[
        '這是實際輸出的語義與特徵摘錄：誰做、對誰做、做什麼，以及事件的時間。',
        '完整紀錄還包含詞形分支與來源位置，可以追查推導的原因。']),
      ('nesting','構詞可以繼續組合',[
        '船加上指小後綴成為小船，再放入數詞構式，就得到兩艘小船。',
        '引擎保存裡面的船與數量，不會把巢狀結構壓成一個無法解釋的詞串。']),
      ('paradigm','由特徵選出正確的成員',[
        '我很好和我們很好，使用不同的繫詞。引擎依主語的數，自動選取成員。',
        '如果故意把複數主語配上單數繫詞，這個語法會拒絕不一致的組合。']),
      ('daily','足以講一段日常生活',[
        '露瑪語也能描述給予、所在的地方，以及禮貌請求。',
        '展示目錄附有二十八個可以直接執行的例子，包含問句、命令與轉述。']),
      ('history','同一個祖語，走向不同分支',[
        '船這個詞沿海岸分支經過兩次音變，沿山地分支則發生另一種變化。',
        '每次變化都有新節點與變更紀錄。舊語言仍然存在，船的意思也保持不變。']),
      ('proof','每個展示結果，都有可重現的證據',[
        '我們驗證了詞根、屈折形式，以及一百九十二種句子條件組合。',
        '錯誤輸入必須被拒絕，歷史專案也要重新開啟並通過重播驗證。']),
      ('end','從一條規則，到一段語言的歷史',[
        '你可以直接修改語言來源，重跑例句，再到工作台查看歷史專案。',
        '語言、詞典、語法小冊、執行腳本和這支影片，都放在同一個展示目錄。']),
    ]


def surface(report,key):
    return report['samples'][key]['observations']['surface']


def render_scene(index,spec,report,total):
    key,title,narration=spec
    im=Image.new('RGB',(W,H),BG); d=ImageDraw.Draw(im)
    d.line((48,78,1232,78),fill=BORDER,width=2)
    text(d,(48,28),'LANGCRAFT   /   LUMA',22,GREEN,bold=True)
    text(d,(1050,28),f'{index+1:02}  /  {total:02}',22,MUTED,mono=True)
    text(d,(48,99),title,40,WHITE,bold=True)
    text(d,(49,160),'真實引擎結果 · 解說動畫',18,MUTED)

    def row(y,label,value,accent=GREEN):
        card(d,(48,y,1232,y+86)); text(d,(72,y+25),label,24,MUTED)
        fit(d,(335,y+21),value,865,36,accent,mono=True)

    if key=='intro':
        text(d,(70,208),'LUMA',124,GREEN,bold=True)
        text(d,(510,260),'露瑪語',64,WHITE,bold=True)
        text(d,(76,368),'一套可執行、可解釋、可追溯的展示語言',31,MUTED)
        for x,big,small in [(76,'77','內容詞與代詞詞根'),(476,'28','可執行展示例句'),(876,'4','歷史快照')]:
            card(d,(x,452,x+325,570));text(d,(x+22,463),big,49,GOLD,bold=True);text(d,(x+115,492),small,19)
    elif key=='inventory':
        card(d,(48,210,1232,300));text(d,(75,230),'a  e  i  o  u',39,GREEN,mono=True);text(d,(560,235),'p t k m n s h l r',32,MUTED,mono=True)
        for i,(word,gloss) in enumerate([('tama','孩子'),('lena','河流'),('palu','船'),('pika','魚'),('maka','吃'),('meli','好')]):
            x=48+(i%3)*403;y=325+(i//3)*123
            card(d,(x,y,x+378,y+104));text(d,(x+23,y+19),word,37,WHITE,mono=True);text(d,(x+255,y+31),gloss,25,GOLD)
    elif key=='morph':
        for x,form,label,color in [(80,'tama','詞根：孩子',GREEN),(480,'ra','數：複數',GOLD),(880,'ke','格：受格',BLUE)]:
            card(d,(x,220,x+320,410),color);text(d,(x+34,250),form,65,color,mono=True);text(d,(x+34,342),label,27)
        text(d,(427,278),'+',40,MUTED);text(d,(827,278),'+',40,MUTED)
        text(d,(83,470),'引擎輸出',24,MUTED);text(d,(420,445),surface(report,'plural_object'),67,WHITE,mono=True)
    elif key=='cases':
        for i,(label,form) in enumerate([('主格','tama'),('受格','tamake'),('屬格','tamano'),('處格','tamase'),('與格','tamali'),('工具格','tamato')]):
            x=48+(i%3)*403;y=220+(i//3)*173
            card(d,(x,y,x+378,y+148));text(d,(x+23,y+17),label,24,MUTED);text(d,(x+23,y+64),form,44,GREEN,mono=True)
    elif key=='sentence':
        tokens=surface(report,'sentence').split()
        for i,(value,label) in enumerate(zip(tokens,['主語 · 孩子','受語 · 魚＋受格','動詞 · 吃'])):
            x=48+i*403;card(d,(x,235,x+378,415),[GREEN,GOLD,BLUE][i]);fit(d,(x+25,259),value,330,61,[GREEN,GOLD,BLUE][i],mono=True);text(d,(x+25,353),label,27)
        text(d,(50,468),'tama   pika-ke   maka',43,WHITE,mono=True)
        text(d,(830,481),'孩子吃魚。',34,MUTED)
    elif key=='tense':
        for y,label,samp in [(207,'單數・現在','sentence'),(302,'複數・過去','past'),(397,'單數・未來','future'),(492,'單數・進行','progressive')]:row(y,label,surface(report,samp))
    elif key=='stance':
        for y,label,samp in [(207,'否定','negative'),(302,'是非問句','question'),(397,'問什麼','what'),(492,'尊敬＋否定＋疑問','polite')]:row(y,label,surface(report,samp),GOLD)
    elif key=='meaning':
        obs=report['samples']['past']['observations']
        card(d,(48,220,1232,570));text(d,(78,240),surface(report,'past'),45,GREEN,mono=True)
        for i,(label,path) in enumerate([('施事','sem.role.actor.sense.core'),('受事','sem.role.patient.sense.core'),('動作','sem.role.predicate.sense.core'),('時間','sem.feature.time')]):
            y=317+i*52;text(d,(80,y),label,24,MUTED);text(d,(224,y),path,23,WHITE,mono=True);text(d,(918,y),obs[path],27,GOLD,mono=True)
    elif key=='nesting':
        for x,y,value,label in [(65,246,'palu','船'),(454,300,'paluni','小船'),(843,354,surface(report,'two_boats'),'兩艘小船')]:
            card(d,(x,y,x+340,y+153));fit(d,(x+22,y+20),value,300,46,GREEN,mono=True);text(d,(x+22,y+97),label,26)
        d.line((405,320,448,374),fill=GOLD,width=4);d.line((794,374,837,428),fill=GOLD,width=4)
        text(d,(80,523),'CountedNoun → Diminutive → boat',29,MUTED,mono=True)
    elif key=='paradigm':
        row(233,'我・單數',surface(report,'copula_sg'));row(340,'我們・複數',surface(report,'copula_pl'),GOLD)
        card(d,(48,459,1232,570));text(d,(76,481),'Copula',31,BLUE,mono=True);text(d,(303,489),'number=sg → i      number=pl → ri',29,WHITE,mono=True)
    elif key=='daily':
        for y,label,samp in [(228,'把魚給孩子','give'),(341,'在河裡游泳','river'),(454,'請喝水','command')]:row(y,label,surface(report,samp))
    elif key=='history':
        def node(x,y,label,value,color):
            card(d,(x,y,x+295,y+112),color);text(d,(x+18,y+12),label,22,MUTED);text(d,(x+18,y+48),value,43,color,mono=True)
        d.line((343,354,471,284),fill=GREEN,width=4);d.line((343,354,471,472),fill=GOLD,width=4);d.line((766,284,900,284),fill=GREEN,width=4)
        text(d,(356,247),'p → h',23,GREEN,mono=True);text(d,(788,235),'h → s',23,GREEN,mono=True);text(d,(351,455),'l → r',23,GOLD,mono=True)
        hist=report['history']['boat']
        node(48,298,'祖語',hist['ancestral'],WHITE);node(471,228,'海岸語',hist['coastal'],GREEN);node(900,228,'現代海岸語',hist['modern'],GREEN);node(471,428,'山地語',hist['upland'],GOLD)
        text(d,(858,464),'意思始終是 BOAT',23,MUTED)
    elif key=='proof':
        for x,value,label in [(48,str(report['check_count']),'正式 CLI 檢查通過'),(451,'192','句子條件組合'),(854,'12','錯誤輸入被拒絕')]:
            card(d,(x,224,x+378,431));text(d,(x+27,250),value,74,GREEN,bold=True);text(d,(x+27,364),label,25)
        text(d,(53,474),'來源 SHA-256  '+report['source_sha256'][:24]+'…',25,MUTED,mono=True)
        text(d,(53,526),'歷史可重開與重播 · 祖先快照保持不變',29,WHITE)
    elif key=='end':
        text(d,(57,213),'規則  →  詞句  →  歷史',61,GREEN,bold=True)
        for y,label,value in [(325,'開始體驗','python showcase/luma/demo.py list'),(420,'編輯語言','grammar.lang  +  lexicon.tsv'),(515,'重現證據','python showcase/luma/verify.py --history')]:
            text(d,(59,y),label,24,MUTED);text(d,(290,y-2),value,27,WHITE,mono=True)
    return im


def timestamp(seconds):
    ms=round(seconds*1000);h,ms=divmod(ms,3600000);m,ms=divmod(ms,60000);s,ms=divmod(ms,1000)
    return f'{h:02}:{m:02}:{s:02},{ms:03}'


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reuse-audio',action='store_true',help='Reuse clips only if the saved narration manifest exactly matches.')
    options=parser.parse_args()
    report=json.loads((BUILD/'verification.json').read_text(encoding='utf-8'))
    assert report['status']=='passed' and report['full'] and len(report['history']['nodes'])==4
    assert hashlib.sha256((HERE/'luma.lang').read_bytes()).hexdigest()==report['source_sha256']
    specs=scene_specs(report)
    audio_dir=BUILD/'audio';audio_dir.mkdir(exist_ok=True)
    frames_dir=BUILD/'frames';frames_dir.mkdir(exist_ok=True)
    manifest=[]
    for i,(_,title,paragraphs) in enumerate(specs):
        for j,p in enumerate(paragraphs):
            manifest.append({'scene':i,'text':p,'path':str(audio_dir/f'{i:02}-{j:02}.wav')})
    if options.reuse_audio:
        assert json.loads((BUILD/'narration.json').read_text(encoding='utf-8'))==manifest, 'Narration changed: regenerate audio first.'
    else:
        (BUILD/'narration.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding='utf-8')
        subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(HERE/'narrate.ps1'),'-Manifest',str(BUILD/'narration.json')],check=True)
    story=['# 影片旁白與分鏡','', '中文旁白：Microsoft Hanhan Desktop，本機合成。影片為依真實輸出製作的解說動畫，不是 GUI 操作錄影。','']
    for i,(_,title,paragraphs) in enumerate(specs):story += [f'## {i+1:02}｜{title}','',*paragraphs,'']
    (HERE/'NARRATION.md').write_text('\n'.join(story),encoding='utf-8')
    clips=[];sample_rate=None
    for item in manifest:
        with wave.open(item['path'],'rb') as f:
            params=(f.getnchannels(),f.getsampwidth(),f.getframerate())
            if sample_rate is None: channels,sample_width,sample_rate=params
            assert params==(channels,sample_width,sample_rate)
            data=f.readframes(f.getnframes());assert any(data),item
            clips.append(dict(item,data=data,duration=len(data)/(channels*sample_width*sample_rate)))
    timeline=[];pcm=bytearray();elapsed=0
    def silence(duration):
        nonlocal elapsed
        count=round(duration*sample_rate);pcm.extend(b'\x00'*(count*channels*sample_width));elapsed+=count/sample_rate
    for i in range(len(specs)):
        start=elapsed;silence(0.35)
        subtitles=[]
        for clip in [x for x in clips if x['scene']==i]:
            substart=elapsed;pcm.extend(clip['data']);elapsed+=clip['duration'];subtitles.append((substart,elapsed,clip['text']));silence(0.25)
        silence(0.5)
        timeline.append(dict(scene=i,start=start,end=elapsed,subtitles=subtitles))
    total_frames=math.ceil(elapsed*FPS);silence(total_frames/FPS-elapsed)
    with wave.open(str(BUILD/'narration.wav'),'wb') as out:
        out.setnchannels(channels);out.setsampwidth(sample_width);out.setframerate(sample_rate);out.writeframes(pcm)
    subtitles=[]
    for row in timeline:
        for start,end,line in row['subtitles']:
            subtitles.append(f'{len(subtitles)+1}\n{timestamp(start)} --> {timestamp(end)}\n{line}\n')
    (BUILD/'luma-demo.zh-TW.srt').write_text('\n'.join(subtitles),encoding='utf-8')
    stills=[render_scene(i,spec,report,len(specs)) for i,spec in enumerate(specs)]
    for i,im in enumerate(stills):im.save(frames_dir/f'scene-{i+1:02}.png')
    sheet=Image.new('RGB',(1280,math.ceil(len(stills)/4)*180),BG)
    for i,im in enumerate(stills):sheet.paste(im.resize((320,180)),((i%4)*320,(i//4)*180))
    sheet.save(BUILD/'storyboard.jpg',quality=94)
    # Use a supplied ffmpeg or the locally installed wheel's bundled binary.
    ffmpeg=os.environ.get('FFMPEG') or shutil.which('ffmpeg')
    if not ffmpeg:
        sys.path.insert(0,str(HERE.parents[2]/'.demo-tools'))
        import imageio_ffmpeg
        ffmpeg=imageio_ffmpeg.get_ffmpeg_exe()
    output=BUILD/'luma-demo.mp4'
    command=[ffmpeg,'-y','-hide_banner','-loglevel','error','-f','rawvideo','-vcodec','rawvideo','-s',f'{W}x{H}','-pix_fmt','rgb24','-r',str(FPS),'-i','-','-i',str(BUILD/'narration.wav'),'-c:v','libx264','-preset','fast','-crf','20','-pix_fmt','yuv420p','-c:a','aac','-b:a','160k','-movflags','+faststart','-shortest',str(output)]
    print(f'Rendering {len(specs)} scenes, {elapsed:.1f}s, {total_frames} frames.',flush=True)
    with (BUILD/'video-encoder.log').open('w',encoding='utf-8') as err:
        process=subprocess.Popen(command,stdin=subprocess.PIPE,stderr=err)
        current=0
        for n in range(total_frames):
            seconds=n/FPS
            while current<len(timeline)-1 and seconds>=timeline[current]['end']:current+=1;print(f'Scene {current+1}/{len(specs)}',flush=True)
            im=stills[current].copy();d=ImageDraw.Draw(im)
            d.rectangle((0,618,W,H),fill='#071216')
            caption=next((s for a,b,s in timeline[current]['subtitles'] if a<=seconds<b),'')
            lines=wrap(d,caption,1150,27)
            assert len(lines)<=2,(current,lines)
            for j,line in enumerate(lines):
                width=d.textbbox((0,0),line,font=font(27))[2]
                text(d,((W-width)/2,632+j*35),line,27)
            d.rectangle((0,H-5,round(W*seconds/elapsed),H),fill=GREEN)
            process.stdin.write(im.tobytes())
        process.stdin.close()
        assert process.wait()==0,(BUILD/'video-encoder.log').read_text()
    # Full decode, not just container existence; validate audio and duration.
    result=subprocess.run([ffmpeg,'-hide_banner','-i',str(output),'-f','null','-'],capture_output=True,text=True,encoding='utf-8',errors='replace')
    assert result.returncode==0,result.stderr
    assert 'Video: h264' in result.stderr and 'Audio: aac' in result.stderr,result.stderr
    (BUILD/'video-decode.log').write_text(result.stderr,encoding='utf-8')
    info=dict(path=output.name,width=W,height=H,fps=FPS,frames=total_frames,duration_seconds=total_frames/FPS,scenes=len(specs),subtitle_cues=len(subtitles),voice='Microsoft Hanhan Desktop / zh-TW',sha256=hashlib.sha256(output.read_bytes()).hexdigest(),source_sha256=report['source_sha256'],full_decode='passed',file_bytes=output.stat().st_size)
    (BUILD/'video-verification.json').write_text(json.dumps(info,indent=2),encoding='utf-8')
    print(json.dumps(info),flush=True)


if __name__=='__main__':main()
