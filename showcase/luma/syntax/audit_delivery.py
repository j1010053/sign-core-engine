"""Check the delivered film against source, CLI evidence, narration and subtitles."""
from pathlib import Path
import hashlib
import json
import re
import wave
from datetime import datetime, timezone
from course import build_course

HERE = Path(__file__).resolve().parent
BUILD = HERE/'build'


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def seconds(value):
    hours, minutes, rest = value.split(':')
    whole, ms = rest.split(',')
    return 3600*int(hours)+60*int(minutes)+int(whole)+int(ms)/1000


def main():
    evidence, scenes = build_course()
    info = json.loads((BUILD/'video-verification.json').read_text(encoding='utf-8'))
    timeline = json.loads((BUILD/'timeline.json').read_text(encoding='utf-8'))
    manifest = json.loads((BUILD/'narration.json').read_text(encoding='utf-8'))
    assert info['status'] == 'passed' and evidence['status'] == 'passed'
    assert info['cli_sha256'] == evidence['cli_sha256']
    for path, expected in [
        (BUILD/info['path'], info['video_sha256']),
        (BUILD/'evidence.json', info['evidence_sha256']),
        (BUILD/'lang-syntax.zh-TW.srt', info['subtitles_sha256']),
        (BUILD/'timeline.json', info['timeline_sha256']),
        (BUILD/'narration.json', info['narration_manifest_sha256']),
        (HERE/'course.py', info['course_sha256']),
        (HERE/'build_video.py', info['renderer_sha256']),
        (HERE/'voice.json', info['voice_config_sha256']),
        (HERE/'speech.py', info['speech_generator_sha256']),
        (BUILD/'speech-generation.json', info['speech_generation_sha256']),
        (BUILD/'audio-mastering.json', info['audio_mastering_sha256']),
    ]:
        assert sha(path) == expected, f'Artifact changed: {path.name}'
    assert info['source_sha256'] == evidence['sources']
    for name, expected in evidence['sources'].items():
        assert sha(HERE/name) == expected, name
    voice = json.loads((HERE/'voice.json').read_text(encoding='utf-8'))
    generation = json.loads((BUILD/'speech-generation.json').read_text(encoding='utf-8'))
    mastering = json.loads((BUILD/'audio-mastering.json').read_text(encoding='utf-8'))
    loudness = json.loads((BUILD/'audio-final-loudness.json').read_text(encoding='utf-8'))
    assert generation['status'] == 'passed'
    assert generation['voice'] == info['voice'] == voice['voice']
    assert generation['manifest_sha256'] == sha(BUILD/'narration.json')
    assert generation['config_sha256'] == sha(HERE/'voice.json')
    assert mastering['master_sha256'] == sha(BUILD/'narration.wav')
    assert mastering['source_sha256'] == sha(BUILD/'narration-source.wav')
    assert mastering['duration_preserved'] and mastering['clipped_pcm_samples'] == 0
    assert voice['pitch'] == '+0Hz'
    assert abs(float(loudness['input_i'])-voice['target_lufs']) < 1
    assert float(loudness['input_tp']) < -1.5
    assert info['audio_sample_rate'] == voice['sample_rate'] == 48000

    records = evidence['records']
    assert len(records) == evidence['count'] == info['cli_runs'] == 33
    rejected = [r for r in records.values() if r['expected_failure']]
    assert len(rejected) == evidence['expected_failures'] == info['expected_rejections'] == 7
    assert all(r['exit_code'] == 1 and r['stderr'] for r in rejected)
    assert all(r['exit_code'] == 0 and 'surface' in r['observations']
               for r in records.values() if not r['expected_failure'])
    # A failed command must fail for the intended reason, not an unrelated parser error.
    rejection_reasons = {
        'word_invalid': 'slot "head" requires [Noun]',
        'generic_invalid': 'slot "head" requires [Noun]',
        'form_invalid': 'value "dual" is outside enum(sg, pl)',
        'form_missing': '$self.syn.number has no value',
        'force_invalid': 'value "command" is outside enum(assertion, question)',
        'copula_invalid': 'equal constraint conflicts: "pl" != "sg"',
        'pair_invalid': 'equal constraint conflicts: "sg" != "pl"',
    }
    for name, message in rejection_reasons.items():
        assert message in records[name]['stderr'], name
    for name, record in records.items():
        transcript = (BUILD/'transcripts'/f'{name}.txt').read_text(encoding='utf-8')
        assert record['command'] in transcript and record['stdout'] in transcript
        assert record['stderr'] in transcript

    phases = [p for scene in scenes for p in scene['phases']]
    assert len(scenes) == info['scenes'] == 16
    assert len(phases) == len(timeline) == len(manifest) == info['phases'] == 32
    source_lines = {name: (HERE/name).read_text(encoding='utf-8').splitlines() for name in evidence['sources']}
    displayed_values = 0
    for i, (phase, saved, audio) in enumerate(zip(phases, timeline, manifest)):
        assert phase['narration'] == saved['narration'] == audio['text']
        assert phase['command'] == records[phase['record']]['command']
        assert phase['record'] == saved['record']
        assert phase['code']['file'] == saved['code']['file']
        assert [list(line) for line in phase['code']['lines']] == saved['code']['lines']
        for number, text in phase['code']['lines']:
            if number is not None:
                assert source_lines[phase['code']['file']][number-1] == text
        for row in phase['rows']:
            record = records[row['evidence']]
            if 'field' in row:
                assert row['value'] == record['observations'][row['field']]
            elif 'stderr_fragment' in row:
                assert row['value'] in record['stderr']
            else:
                assert row['value'] in record['stdout']
            displayed_values += 1
        assert sha(audio['path']) == saved['audio_sha256']
        generated = generation['clips'][i]
        assert generated['text'] == audio['text']
        assert generated['wav_sha256'] == saved['audio_sha256']
        assert generated['clipped_samples'] == 0 and generated['sentence_boundaries'] > 0
        with wave.open(audio['path'], 'rb') as wav:
            clip_duration = wav.getnframes()/wav.getframerate()
            assert wav.getframerate() == 48000
        assert abs(saved['speech_end']-saved['speech_start']-clip_duration) < .001
        assert saved['audio_rms'] > 100
        assert saved['start'] < saved['speech_start'] < saved['speech_end'] < saved['end']
        if i:
            assert abs(timeline[i-1]['end']-saved['start']) < .001

    cues = (BUILD/'lang-syntax.zh-TW.srt').read_text(encoding='utf-8').strip().split('\n\n')
    assert len(cues) == info['subtitle_cues'] == 32
    for i, (cue, row) in enumerate(zip(cues, timeline)):
        number, time, text = cue.split('\n', 2)
        start, end = [seconds(t) for t in time.split(' --> ')]
        assert int(number) == i+1 and text == row['narration']
        assert abs(start-row['speech_start']) <= .001
        assert abs(end-row['speech_end']) <= .001
    assert timeline[-1]['end'] <= info['duration_seconds']
    assert info['duration_seconds']-timeline[-1]['end'] < 1/info['fps']
    assert abs(info['frames']/info['fps']-info['duration_seconds']) < .001
    decode_log = (BUILD/'video-decode.log').read_text(encoding='utf-8')
    assert 'Video: h264' in decode_log and 'Audio: aac' in decode_log and '1920x1080' in decode_log
    assert info['strict_full_decode'] == 'passed'
    assert int(re.findall(r'^frame=(\d+)$', decode_log, re.M)[-1]) == info['frames']
    for name in ['storyboard.jpg', 'poster.jpg', 'video-contact-sheet.jpg']:
        assert (BUILD/name).stat().st_size > 10000, name

    links = 0
    audit_path = BUILD/'delivery-audit.json'
    for document in ['README.md', 'SCRIPT.md', 'CHAPTERS.md', 'VOICE_REVIEW.md']:
        file = HERE/document
        for target in re.findall(r'\[[^\]]*\]\(([^)]+)\)', file.read_text(encoding='utf-8')):
            if '://' in target or target.startswith('#'):
                continue
            local = (file.parent/target.split('#')[0]).resolve()
            assert local == audit_path.resolve() or local.exists(), (document, target)
            links += 1
    result = dict(status='passed', checked_at_utc=datetime.now(timezone.utc).isoformat(),
                  source_files=len(evidence['sources']), cli_runs=33, expected_rejections=7,
                  chapters=16, phases=32, verified_displayed_values=displayed_values,
                  subtitle_cues=32, non_silent_audio_clips=32, local_document_links=links,
                  video_sha256=info['video_sha256'], duration_seconds=info['duration_seconds'],
                  voice=info['voice'], audio_sample_rate=info['audio_sample_rate'],
                  encoded_loudness_lufs=float(loudness['input_i']),
                  encoded_true_peak_dbfs=float(loudness['input_tp']),
                  clipped_mastered_pcm_samples=0,
                  strict_decode_report='video-decode.log',
                  visual_review_sheet='video-contact-sheet.jpg')
    audit_path.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding='utf-8')
    print(json.dumps(result), flush=True)


if __name__ == '__main__':
    main()
