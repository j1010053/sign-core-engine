"""Neural narration and gentle mastering. Only narration text is sent to TTS."""
from pathlib import Path
import argparse
import array
import asyncio
import hashlib
import importlib.metadata
import json
import math
import os
import shutil
import subprocess
import sys
import wave

HERE = Path(__file__).resolve().parent
BUILD = HERE/'build'


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def settings():
    return json.loads((HERE/'voice.json').read_text(encoding='utf-8'))


def ffmpeg_path():
    result = os.environ.get('FFMPEG') or shutil.which('ffmpeg')
    if result:
        return result
    local = list((HERE.parents[3]/'.demo-tools/imageio_ffmpeg/binaries').glob('ffmpeg-*.exe'))
    if local:
        return str(local[0])
    import imageio_ffmpeg
    return imageio_ffmpeg.get_ffmpeg_exe()


def measure_loudness(path):
    cfg = settings()
    result = subprocess.run([
        ffmpeg_path(), '-hide_banner', '-nostats', '-i', str(path), '-vn',
        '-af', f'loudnorm=I={cfg["target_lufs"]}:TP={cfg["true_peak_dbfs"]}:LRA={cfg["loudness_range_lu"]}:print_format=json',
        '-f', 'null', '-'], capture_output=True, encoding='utf-8')
    assert result.returncode == 0, result.stderr
    return json.JSONDecoder().raw_decode(result.stderr[result.stderr.rfind('{'):])[0]


def master_track(source, destination):
    """Two-pass whole-track normalization, preserving duration and sentence timing."""
    cfg = settings()
    measured = measure_loudness(source)
    filters = (f'loudnorm=I={cfg["target_lufs"]}:TP={cfg["true_peak_dbfs"]}:LRA={cfg["loudness_range_lu"]}'
               f':measured_I={measured["input_i"]}:measured_TP={measured["input_tp"]}'
               f':measured_LRA={measured["input_lra"]}:measured_thresh={measured["input_thresh"]}'
               f':offset={measured["target_offset"]}:linear=true:print_format=json')
    result = subprocess.run([ffmpeg_path(), '-y', '-hide_banner', '-nostats', '-i', str(source),
                             '-af', filters, '-ar', str(cfg['sample_rate']), '-ac', '1',
                             '-c:a', 'pcm_s16le', str(destination)], capture_output=True, encoding='utf-8')
    assert result.returncode == 0, result.stderr
    applied = json.JSONDecoder().raw_decode(result.stderr[result.stderr.rfind('{'):])[0]
    with wave.open(str(source), 'rb') as before, wave.open(str(destination), 'rb') as after:
        assert before.getnframes() == after.getnframes(), 'Mastering changed the audio duration.'
        values = array.array('h', after.readframes(after.getnframes()))
    assert not any(abs(v) >= 32767 for v in values), 'Clipped mastered audio.'
    assert abs(float(applied['output_i'])-cfg['target_lufs']) < 1
    assert float(applied['output_tp']) <= cfg['true_peak_dbfs']+.15
    report = dict(settings=cfg, input=measured, applied=applied,
                  master_sha256=sha(destination), source_sha256=sha(source),
                  clipped_pcm_samples=0, duration_preserved=True,
                  processing='Short edge fades, whole-track two-pass loudness normalization; no pitch shifting, time stretching, denoising or reverb.')
    (BUILD/'audio-mastering.json').write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding='utf-8')
    return report


async def synthesize(manifest_path, refresh=False):
    # This optional workspace dependency directory does not alter the user's Python.
    local = HERE.parents[3]/'.demo-tools/tts'
    if local.is_dir():
        sys.path.insert(0, str(local))
    import edge_tts
    cfg = settings()
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    audio_dir = (BUILD/cfg['audio_dir']).resolve()
    audio_dir.mkdir(exist_ok=True)
    source_dir = audio_dir/'source'
    source_dir.mkdir(exist_ok=True)
    semaphore = asyncio.Semaphore(2)
    results = [None]*len(manifest)

    async def one(index, clip):
        async with semaphore:
            output = Path(clip['path']).resolve()
            assert output.parent == audio_dir, 'Manifest audio path escapes its intended directory.'
            recipe = dict(text=clip['text'], voice=cfg['voice'], rate=cfg['rate'],
                          pitch=cfg['pitch'], volume=cfg['volume'], sample_rate=cfg['sample_rate'])
            recipe_hash = hashlib.sha256(json.dumps(recipe, ensure_ascii=False, sort_keys=True).encode()).hexdigest()
            meta_path = audio_dir/(output.stem+'.json')
            mp3 = source_dir/(output.stem+'.mp3')
            boundaries = source_dir/(output.stem+'.jsonl')
            if not refresh and meta_path.exists() and output.exists():
                meta = json.loads(meta_path.read_text(encoding='utf-8'))
                if (meta['recipe_sha256'] == recipe_hash and meta['wav_sha256'] == sha(output)
                        and mp3.exists() and meta['source_mp3_sha256'] == sha(mp3)
                        and boundaries.exists() and meta['boundaries_sha256'] == sha(boundaries)):
                    results[index] = meta
                    print(f'Cached clip {index+1}/{len(manifest)}', flush=True)
                    return
            for attempt in range(3):
                try:
                    # Only clip text and voice/prosody settings cross the network.
                    communicator = edge_tts.Communicate(clip['text'], cfg['voice'], rate=cfg['rate'],
                                                       volume=cfg['volume'], pitch=cfg['pitch'])
                    await communicator.save(str(mp3), str(boundaries))
                    break
                except Exception:
                    if attempt == 2:
                        raise
                    await asyncio.sleep(1+attempt*2)
            # Tiny fades occur at silent clip edges, avoiding clicks at concatenation.
            subprocess.run([ffmpeg_path(), '-y', '-v', 'error', '-i', str(mp3),
                            '-af', 'afade=t=in:d=0.006,areverse,afade=t=in:d=0.012,areverse',
                            '-ar', str(cfg['sample_rate']), '-ac', '1', '-c:a', 'pcm_s16le', str(output)], check=True)
            with wave.open(str(output), 'rb') as wav:
                duration = wav.getnframes()/wav.getframerate()
                values = array.array('h', wav.readframes(wav.getnframes()))
            events = [json.loads(line) for line in boundaries.read_text(encoding='utf-8').splitlines() if line]
            assert events, f'No speech boundary metadata: {output.name}'
            assert 2 < duration < 40, (output.name, duration)
            assert all(e['offset']/1e7 < duration+.1 for e in events)
            rms = math.sqrt(sum(v*v for v in values)/len(values))
            assert rms > 100 and not any(abs(v) >= 32767 for v in values), output.name
            meta = dict(file=output.name, text=clip['text'], recipe_sha256=recipe_hash,
                        wav_sha256=sha(output), source_mp3_sha256=sha(mp3), boundaries_sha256=sha(boundaries),
                        seconds=duration, sample_rate=cfg['sample_rate'], rms=round(rms, 2),
                        peak_dbfs=20*math.log10(max(abs(v) for v in values)/32768),
                        clipped_samples=0, sentence_boundaries=len(events), **{k: cfg[k] for k in ['voice','rate','pitch','volume']})
            meta_path.write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding='utf-8')
            results[index] = meta
            print(f'Synthesized clip {index+1}/{len(manifest)}: {duration:.2f}s', flush=True)

    await asyncio.gather(*(one(i, clip) for i, clip in enumerate(manifest)))
    report = dict(status='passed', provider=cfg['provider'], voice=cfg['voice'],
                  edge_tts_version=importlib.metadata.version('edge-tts'), config_sha256=sha(HERE/'voice.json'),
                  manifest_sha256=sha(manifest_path), native_audio_format=cfg['native_audio_format'],
                  processing_sample_rate=cfg['sample_rate'], clips=results)
    (BUILD/'speech-generation.json').write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding='utf-8')
    print(f'Completed {len(results)} neural narration clips.', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--manifest', type=Path, default=BUILD/'narration.json')
    parser.add_argument('--refresh', action='store_true')
    options = parser.parse_args()
    asyncio.run(synthesize(options.manifest, options.refresh))
