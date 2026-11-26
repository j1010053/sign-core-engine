"""Render a code-first .lang walkthrough from verified source and CLI evidence."""
from pathlib import Path
from functools import lru_cache
import argparse
import array
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import wave
from PIL import Image, ImageDraw, ImageFont
from course import build_course
from speech import settings as speech_settings, master_track, measure_loudness

HERE = Path(__file__).resolve().parent
BUILD = HERE/'build'
W, H, FPS = 1920, 1080, 12
BG = '#091419'
PANEL = '#101f27'
WHITE = '#edf4f4'
MUTED = '#92abb6'
BORDER = '#29404b'
COLORS = dict(green='#80e0bd', gold='#f4ce84', coral='#f0a495', blue='#91c9f0')
FONT = Path('C:/Windows/Fonts/msjh.ttc')
BOLD = Path('C:/Windows/Fonts/msjhbd.ttc')
MONO = Path('C:/Windows/Fonts/consola.ttf')


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


@lru_cache(maxsize=100)
def font(size, bold=False, mono=False):
    return ImageFont.truetype(str(MONO if mono else BOLD if bold else FONT), size)


def write(d, xy, value, size=28, color=WHITE, bold=False, mono=False):
    d.text(xy, str(value), font=font(size, bold, mono), fill=color)


def width(text, size, mono=False, bold=False):
    return font(size, bold, mono).getlength(str(text))


def fitted(d, xy, value, available, size=34, color=WHITE, mono=False, minimum=25):
    while width(value, size, mono) > available and size > minimum:
        size -= 1
    assert width(value, size, mono) <= available, (value, available)
    write(d, xy, value, size, color, mono=mono)


def wrap(value, available, size, mono=False):
    result, line = [], ''
    for char in value:
        if width(line+char, size, mono) > available and line:
            result.append(line)
            line = char
        else:
            line += char
    if line:
        result.append(line)
    return result


def command_lines(command, available=1760, size=24):
    lines, line = [], '$'
    for word in command.split():
        if width(line+' '+word, size, True) > available:
            lines.append(line)
            line = '  '+word
        else:
            line += ' '+word
    if line:
        lines.append(line)
    assert len(lines) <= 2, lines
    return lines


KEYWORDS = set('sign trait marker global paradigm belongs syn phon sem prag slots slot_features feature senses roles realization case base constraints map autofill when Symbol Class'.split())
TOKEN = re.compile(r'(\$[\w.]+|/[^/]*?/|=>|==|\b[A-Za-z_]\w*\b|[\[\]{}<>])')


def colored_code(d, x, y, line, size):
    cursor = 0
    for token in TOKEN.finditer(line):
        plain = line[cursor:token.start()]
        write(d, (x, y), plain, size, WHITE, mono=True)
        x += width(plain, size, True)
        text = token.group()
        color = WHITE
        if text in KEYWORDS:
            color = COLORS['blue']
        elif text.startswith('/') or text.isupper():
            color = COLORS['green']
        elif text.startswith('$') or text in ('=>', '==', 'enum', 'equal'):
            color = COLORS['gold']
        elif text in '[]{}<>':
            color = '#af9fe1'
        write(d, (x, y), text, size, color, mono=True)
        x += width(text, size, True)
        cursor = token.end()
    write(d, (x, y), line[cursor:], size, WHITE, mono=True)


def render_phase(scene, phase, scene_index, phase_index, scene_count, evidence):
    im = Image.new('RGB', (W, H), BG)
    d = ImageDraw.Draw(im)
    write(d, (50, 28), '.lang  /  語法與功能', 27, COLORS['green'], True)
    write(d, (1320, 31), 'LANGCRAFT  ·  LUMA EXAMPLES', 24, MUTED, mono=True)
    d.line((50, 79, 1870, 79), fill=BORDER, width=2)
    write(d, (50, 103), scene['title'], 45, WHITE, True)
    write(d, (1734, 111), f'{scene_index+1:02}/{scene_count:02}', 30, MUTED, mono=True)
    write(d, (52, 166), scene['subtitle'], 25, MUTED)
    for box in [(50, 219, 1245, 843), (1270, 219, 1870, 843)]:
        d.rounded_rectangle(box, radius=14, fill=PANEL, outline=BORDER, width=2)
    d.ellipse((73, 242, 84, 253), fill=COLORS['green'])
    write(d, (101, 231), phase['code']['file'], 28, WHITE, mono=True)
    write(d, (929, 237), '來源節錄 · 真實行號', 22, MUTED)
    d.line((51, 276, 1244, 276), fill=BORDER, width=1)
    write(d, (1296, 232), '執行結果', 27, COLORS['green'], True)
    rejected = evidence['records'][phase['record']]['expected_failure']
    write(d, (1733, 238), '拒絕輸入' if rejected else 'CLI 摘錄', 22, COLORS['coral'] if rejected else MUTED)
    d.line((1271, 276, 1869, 276), fill=BORDER, width=1)

    source = phase['code']['lines']
    leading = min(38, 541//len(source))
    size = min(32, leading)
    while any(width(line, size, True) > 1087 for _, line in source):
        size -= 1
    assert size >= 26, (scene['title'], size)
    for i, (number, line) in enumerate(source):
        y = 290+i*leading
        assert y+size <= 838
        if number is None:
            if line:
                write(d, (135, y-2), '…  中間程式碼省略', 22, MUTED)
            continue
        assert (HERE/phase['code']['file']).read_text(encoding='utf-8').splitlines()[number-1] == line
        active = any(term in line for term in phase['highlight'])
        if active:
            d.rectangle((113, y-1, 1230, y+leading-1), fill='#233c41')
            d.rectangle((113, y-1, 117, y+leading-1), fill=COLORS['green'])
        write(d, (64, y+2), str(number).rjust(3), 22, MUTED, mono=True)
        colored_code(d, 131, y, line, size)

    y = 298
    for row in phase['rows']:
        value = row['value']
        label = row['label']
        color = COLORS[row['color']]
        fitted(d, (1297, y), label, 544, 22, MUTED, minimum=20)
        value_size = 39 if len(value) < 25 and value.isascii() else 29
        value_lines = wrap(value, 540, value_size, mono=value.isascii())
        assert len(value_lines) <= 3, value
        for j, line in enumerate(value_lines):
            write(d, (1297, y+36+j*(value_size+5)), line, value_size, color, mono=value.isascii())
        y += 36+len(value_lines)*(value_size+5)+24
    assert y <= 724, (scene['title'], y)
    d.line((1297, 730, 1842, 730), fill=BORDER, width=1)
    note_lines = wrap(phase['note'], 536, 25)
    assert len(note_lines) <= 2, phase['note']
    for j, line in enumerate(note_lines):
        write(d, (1297, 751+j*34), line, 25, MUTED)

    d.rounded_rectangle((50, 859, 1870, 974), 12, fill='#0c1c23', outline=BORDER, width=1)
    for i, line in enumerate(command_lines(phase['command'])):
        write(d, (72, 870+i*28), line, 24, COLORS['green'] if i == 0 else WHITE, mono=True)
    write(d, (73, 938), '命令於 syntax/ 執行 · 完整診斷及 trace 見附檔 · 依實際執行結果製作的解說動畫', 20, MUTED)
    return im


def caption_on(image, caption):
    d = ImageDraw.Draw(image)
    lines = wrap(caption, 1790, 29)
    assert len(lines) <= 2, caption
    first_y = 1001 if len(lines) == 1 else 985
    for i, line in enumerate(lines):
        write(d, ((W-width(line, 29))/2, first_y+i*36), line, 29)
    return image


def timestamp(seconds):
    ms = round(seconds*1000)
    h, ms = divmod(ms, 3600000)
    m, ms = divmod(ms, 60000)
    s, ms = divmod(ms, 1000)
    return f'{h:02}:{m:02}:{s:02},{ms:03}'


def ffmpeg_path():
    result = os.environ.get('FFMPEG') or shutil.which('ffmpeg')
    if result:
        return result
    local = list((HERE.parents[3]/'.demo-tools/imageio_ffmpeg/binaries').glob('ffmpeg-*.exe'))
    if local:
        return str(local[0])
    import imageio_ffmpeg
    return imageio_ffmpeg.get_ffmpeg_exe()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--prepare', action='store_true', help='Prepare frames, narration and script without synthesizing or encoding.')
    parser.add_argument('--reuse-audio', action='store_true', help='Reuse audio only with exactly matching narration manifest.')
    args = parser.parse_args()
    voice = speech_settings()
    evidence, scenes = build_course()
    assert evidence['status'] == 'passed'
    for name, expected in evidence['sources'].items():
        assert sha(HERE/name) == expected, f'Stale source evidence: {name}'
    cli = HERE.parents[2]/'target/debug'/('conlang.exe' if sys.platform == 'win32' else 'conlang')
    assert sha(cli) == evidence['cli_sha256'], 'CLI changed: rerun verify.py'
    frames = BUILD/'frames'
    audio = BUILD/voice['audio_dir']
    frames.mkdir(exist_ok=True)
    audio.mkdir(exist_ok=True)
    manifest = []
    flat = []
    script = ['# .lang 語法與功能：影片分鏡與旁白', '',
              f'中文合成旁白：Microsoft {voice["voice"]}，語速 {voice["rate"]}，原始音高。畫面為來源與真實 CLI 結果的解說動畫。', '',
              '所有程式碼均取自附檔，保留原始行號；`…` 表示中間省略。右側為經核對的輸出摘錄，原始診斷與完整 trace 見 `build/transcripts/`。', '']
    for i, scene in enumerate(scenes):
        script += [f'## {i+1:02}｜{scene["title"]}', '', scene['subtitle'], '']
        for j, phase in enumerate(scene['phases']):
            manifest.append(dict(scene=i, phase=j, text=phase['narration'], path=str(audio/f'{i+1:02}-{j+1:02}.wav')))
            base = render_phase(scene, phase, i, j, len(scenes), evidence)
            preview = caption_on(base.copy(), phase['narration'])
            preview.save(frames/f'{i+1:02}-{j+1:02}.png')
            flat.append(dict(scene=i, phase=j, spec=phase, image=base))
            script += [phase['narration'], '', f'重點：{phase["note"]}', '',
                       f'輸出證據：[`{phase["record"]}`](build/transcripts/{phase["record"]}.txt)', '',
                       '```powershell', phase['command'], '```', '']
    (HERE/'SCRIPT.md').write_text('\n'.join(script), encoding='utf-8')
    manifest_path = BUILD/'narration.json'
    if args.reuse_audio:
        assert json.loads(manifest_path.read_text(encoding='utf-8')) == manifest, 'Narration changed: regenerate the clips.'
    else:
        manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding='utf-8')
    sheet = Image.new('RGB', (1920, 270*math.ceil(len(scenes)/4)), BG)
    for i, scene in enumerate(scenes):
        preview = Image.open(frames/f'{i+1:02}-02.png')
        sheet.paste(preview.resize((480, 270), Image.Resampling.LANCZOS), ((i%4)*480, (i//4)*270))
    sheet.save(BUILD/'storyboard.jpg', quality=95)
    Image.open(frames/'01-01.png').save(BUILD/'poster.jpg', quality=95)
    if args.prepare:
        print(f'Prepared {len(scenes)} chapters, {len(manifest)} exact-source frames and narration clips.', flush=True)
        return
    if not args.reuse_audio:
        subprocess.run([sys.executable, str(HERE/'speech.py'), '--manifest', str(manifest_path)], check=True)
    generation = json.loads((BUILD/'speech-generation.json').read_text(encoding='utf-8'))
    assert generation['manifest_sha256'] == sha(manifest_path), 'Narration generation is stale.'
    assert generation['config_sha256'] == sha(HERE/'voice.json'), 'Voice settings changed: regenerate narration.'
    assert len(generation['clips']) == len(manifest)

    pcm = bytearray()
    timeline = []
    params = None
    for i, (item, frame) in enumerate(zip(manifest, flat)):
        assert sha(item['path']) == generation['clips'][i]['wav_sha256'], 'Narration clip changed.'
        with wave.open(item['path'], 'rb') as f:
            this_params = (f.getnchannels(), f.getsampwidth(), f.getframerate())
            params = params or this_params
            assert params == this_params and params[1] == 2
            data = f.readframes(f.getnframes())
        channels, sample_width, sample_rate = params
        samples = array.array('h', data)
        rms = math.sqrt(sum(v*v for v in samples)/len(samples))
        assert rms > 100, (item['path'], 'silent narration', rms)
        bytes_second = channels*sample_width*sample_rate
        start = len(pcm)/bytes_second
        pcm.extend(b'\0'*(round(voice['leading_pause_seconds']*sample_rate)*channels*sample_width))
        speech_start = len(pcm)/bytes_second
        pcm.extend(data)
        speech_end = len(pcm)/bytes_second
        tail = voice['chapter_pause_seconds'] if item['phase'] == 1 else voice['trailing_pause_seconds']
        pcm.extend(b'\0'*(round(tail*sample_rate)*channels*sample_width))
        timeline.append(dict(scene=item['scene'], phase=item['phase'], start=start,
                             speech_start=speech_start, speech_end=speech_end,
                             end=len(pcm)/bytes_second, narration=item['text'],
                             audio_sha256=sha(item['path']), audio_rms=round(rms, 2),
                             record=frame['spec']['record'], code=frame['spec']['code']))
    total_frames = math.ceil(len(pcm)/bytes_second*FPS)
    padding = round(total_frames/FPS*sample_rate)-len(pcm)//(channels*sample_width)
    pcm.extend(b'\0'*(padding*channels*sample_width))
    duration = total_frames/FPS
    with wave.open(str(BUILD/'narration-source.wav'), 'wb') as out:
        out.setnchannels(channels)
        out.setsampwidth(sample_width)
        out.setframerate(sample_rate)
        out.writeframes(pcm)
    master_track(BUILD/'narration-source.wav', BUILD/'narration.wav')
    subtitle_rows = [f'{i+1}\n{timestamp(t["speech_start"])} --> {timestamp(t["speech_end"])}\n{t["narration"]}\n'
                     for i, t in enumerate(timeline)]
    (BUILD/'lang-syntax.zh-TW.srt').write_text('\n'.join(subtitle_rows), encoding='utf-8')
    chapter_lines = ['# 影片章節', '', '| 起點 | .lang 語法與功能 |', '|---|---|']
    for i, scene in enumerate(scenes):
        start = timeline[2*i]['start']
        chapter_lines.append(f'| {int(start)//60:02}:{int(start)%60:02} | {scene["title"]} |')
    chapter_lines += ['', f'總長 {int(duration)//60} 分 {round(duration)%60:02} 秒；16 章，32 段中文旁白與字幕。', '']
    (HERE/'CHAPTERS.md').write_text('\n'.join(chapter_lines), encoding='utf-8')
    (BUILD/'timeline.json').write_text(json.dumps(timeline, ensure_ascii=False, indent=2), encoding='utf-8')

    ffmpeg = ffmpeg_path()
    output = BUILD/'lang-syntax.mp4'
    command = [ffmpeg, '-y', '-hide_banner', '-loglevel', 'error', '-f', 'rawvideo', '-vcodec', 'rawvideo',
               '-s', f'{W}x{H}', '-pix_fmt', 'rgb24', '-r', str(FPS), '-i', '-', '-i', str(BUILD/'narration.wav'),
               '-c:v', 'libx264', '-preset', 'fast', '-crf', '19', '-pix_fmt', 'yuv420p',
               '-c:a', 'aac', '-b:a', voice['aac_bitrate'], '-ar', str(voice['sample_rate']), '-movflags', '+faststart', str(output)]
    print(f'Rendering {len(scenes)} chapters, {duration:.2f}s, {total_frames} frames.', flush=True)
    log_path = BUILD/'video-encoder.log'
    with log_path.open('w', encoding='utf-8') as err:
        process = subprocess.Popen(command, stdin=subprocess.PIPE, stderr=err)
        current = 0
        decorated = None
        decorated_key = None
        for n in range(total_frames):
            seconds = n/FPS
            while current < len(timeline)-1 and seconds >= timeline[current]['end']:
                current += 1
                if current % 2 == 0:
                    print(f'Chapter {current//2+1}/{len(scenes)}', flush=True)
            row = timeline[current]
            speaking = row['speech_start'] <= seconds < row['speech_end']
            key = (current, speaking)
            if decorated_key != key:
                decorated = flat[current]['image'].copy()
                if speaking:
                    caption_on(decorated, row['narration'])
                decorated_key = key
            image = decorated.copy()
            ImageDraw.Draw(image).rectangle((0, H-5, round(W*seconds/duration), H), fill=COLORS['green'])
            process.stdin.write(image.tobytes())
        process.stdin.close()
        assert process.wait() == 0, log_path.read_text()

    # Decode every video and audio frame, with corrupt input treated as an error.
    decode = subprocess.run([ffmpeg, '-hide_banner', '-xerror', '-err_detect', 'explode', '-i', str(output),
                             '-map', '0:v:0', '-map', '0:a:0', '-f', 'null', '-', '-progress', 'pipe:1'],
                            capture_output=True, encoding='utf-8', errors='replace')
    assert decode.returncode == 0, decode.stderr
    assert 'Video: h264' in decode.stderr and 'Audio: aac' in decode.stderr
    actual_frames = int(re.findall(r'^frame=(\d+)$', decode.stdout, re.M)[-1])
    assert actual_frames == total_frames, (actual_frames, total_frames)
    (BUILD/'video-decode.log').write_text(decode.stderr+decode.stdout, encoding='utf-8')

    # Extract both phases of every chapter from the finished MP4 for visual review.
    sample_frames = [round((t['speech_start']+t['speech_end'])/2*FPS) for t in timeline]
    select = '+'.join(f'eq(n\\,{n})' for n in sample_frames)
    subprocess.run([ffmpeg, '-y', '-v', 'error', '-i', str(output), '-vf', f'select={select},scale=480:270',
                    '-fps_mode', 'vfr', str(frames/'decoded-%02d.png')], check=True)
    contact = Image.new('RGB', (1920, 270*math.ceil(len(timeline)/4)), BG)
    for i in range(len(timeline)):
        still = Image.open(frames/f'decoded-{i+1:02}.png')
        contact.paste(still, ((i%4)*480, (i//4)*270))
    contact.save(BUILD/'video-contact-sheet.jpg', quality=96)
    final_loudness = measure_loudness(output)
    assert abs(float(final_loudness['input_i'])-voice['target_lufs']) < 1
    assert float(final_loudness['input_tp']) < -1.5, 'Encoded true peak exceeds headroom.'
    (BUILD/'audio-final-loudness.json').write_text(json.dumps(final_loudness, indent=2), encoding='utf-8')
    info = dict(status='passed', path=output.name, width=W, height=H, fps=FPS, frames=actual_frames,
                duration_seconds=duration, scenes=len(scenes), phases=len(timeline), subtitle_cues=len(subtitle_rows),
                voice=voice['voice'], voice_config_sha256=sha(HERE/'voice.json'),
                speech_generator_sha256=sha(HERE/'speech.py'), speech_generation_sha256=sha(BUILD/'speech-generation.json'),
                audio_mastering_sha256=sha(BUILD/'audio-mastering.json'), audio_sample_rate=sample_rate,
                encoded_loudness_lufs=float(final_loudness['input_i']), encoded_true_peak_dbfs=float(final_loudness['input_tp']),
                source_sha256=evidence['sources'],
                cli_sha256=evidence['cli_sha256'], evidence_sha256=sha(BUILD/'evidence.json'),
                course_sha256=sha(HERE/'course.py'), renderer_sha256=sha(__file__),
                video_sha256=sha(output), subtitles_sha256=sha(BUILD/'lang-syntax.zh-TW.srt'),
                timeline_sha256=sha(BUILD/'timeline.json'), narration_manifest_sha256=sha(manifest_path),
                file_bytes=output.stat().st_size, strict_full_decode='passed',
                audio_non_silent_clips=len(timeline), decoded_sample_frames=sample_frames,
                cli_runs=evidence['count'], expected_rejections=evidence['expected_failures'])
    (BUILD/'video-verification.json').write_text(json.dumps(info, ensure_ascii=False, indent=2), encoding='utf-8')
    print(json.dumps({k: info[k] for k in ['status', 'path', 'duration_seconds', 'frames', 'file_bytes', 'cli_runs']}), flush=True)


if __name__ == '__main__':
    main()
