#!/usr/bin/env python3
"""按 assets/audio/vo/vo-lines.json 合成旁白，并按时间线把旁白与拟音混成成片音轨。

旁白用 edge-tts 在线合成，输出 assets/audio/vo/<id>.mp3 与实测时长 assets/audio/vo/vo-meta.json。
混音流程与 build_mix.py 相同：拟音按时间线的 cues 落位，旁白按 voice 段落落位，最后整体归一到
目标响度、真峰值低于上限。旁白段落内不压拟音，两轨同时出声时旁白响度更高。
"""

import argparse
import json
import shutil
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf

from build_mix import (  # noqa: E402
    FFMPEG_BIN,
    PROMO_ROOT,
    TARGET_SR,
    apply_micro_fade,
    derive_custom_sfx,
    load_stereo_48k,
    measure_ebur128,
    true_peak_limit_stereo,
)

VO_DIR = PROMO_ROOT / "assets/audio/vo"
VO_LINES = VO_DIR / "vo-lines.json"
VO_META = VO_DIR / "vo-meta.json"


def synth_line(line: dict, out_mp3: Path) -> None:
    for attempt in range(4):
        proc = subprocess.run(
            [
                "edge-tts",
                "--voice", line["voice"],
                "--rate", line["rate"],
                "--text", line["text"],
                "--write-media", str(out_mp3),
            ],
            capture_output=True,
            text=True,
        )
        if proc.returncode == 0 and out_mp3.is_file() and out_mp3.stat().st_size > 1000:
            return
    raise RuntimeError(f"edge-tts 合成失败：{line['id']} {proc.stderr.strip()}")


def trim_silence(audio: np.ndarray, threshold_db: float = -45.0) -> np.ndarray:
    """裁掉首尾静音，只留人声。"""
    peak = float(np.abs(audio).max())
    if peak < 1e-9:
        return audio
    threshold = peak * (10.0 ** (threshold_db / 20.0))
    mask = np.abs(audio).max(axis=1) > threshold
    idx = np.nonzero(mask)[0]
    if len(idx) == 0:
        return audio
    pad = int(0.01 * TARGET_SR)
    return audio[max(0, idx[0] - pad) : min(len(audio), idx[-1] + pad)]


def speech_duration(audio: np.ndarray) -> float:
    """人声有效时长，10 ms 窗内能量高于峰值 -35 dB 的累计时间。"""
    win = int(0.01 * TARGET_SR)
    energy = np.sqrt(np.convolve((audio ** 2).mean(axis=1), np.ones(win) / win, mode="same"))
    peak = float(energy.max())
    return float((energy > peak * 10.0 ** (-35.0 / 20.0)).sum() / TARGET_SR)


def normalise_rms(audio: np.ndarray, target_db: float) -> np.ndarray:
    """按有声部分的均方根归一，让各句旁白听感一致。"""
    win = int(0.05 * TARGET_SR)
    energy = np.sqrt(np.convolve((audio ** 2).mean(axis=1), np.ones(win) / win, mode="same"))
    loud = energy > energy.max() * 10.0 ** (-30.0 / 20.0)
    rms = float(np.sqrt((audio[loud] ** 2).mean())) if loud.any() else 0.0
    if rms < 1e-9:
        return audio
    return audio * (10.0 ** (target_db / 20.0) / rms)


def ensure_vo(force: bool) -> dict:
    lines = json.loads(VO_LINES.read_text(encoding="utf-8"))["lines"]
    VO_DIR.mkdir(parents=True, exist_ok=True)
    meta = json.loads(VO_META.read_text(encoding="utf-8")) if VO_META.is_file() else {}
    for line in lines:
        mp3 = VO_DIR / f"{line['id']}.mp3"
        cached = meta.get(line["id"], {})
        fresh = cached.get("text") == line["text"] and cached.get("voice") == line["voice"] and cached.get("rate") == line["rate"]
        if force or not fresh or not mp3.is_file():
            synth_line(line, mp3)
            fresh = False
        audio = trim_silence(load_stereo_48k(mp3))
        meta[line["id"]] = {
            "text": line["text"],
            "voice": line["voice"],
            "rate": line["rate"],
            "file_duration_s": round(sf.info(str(mp3)).duration, 3),
            "speech_duration_s": round(speech_duration(audio), 3),
        }
        print(f"[vo] {line['id']} {meta[line['id']]['speech_duration_s']}s  {line['text']}")
    VO_META.write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return meta


def main() -> None:
    parser = argparse.ArgumentParser(description="合成旁白并按时间线混出成片音轨。")
    parser.add_argument("--timeline", default=str(PROMO_ROOT / "timeline.json"))
    parser.add_argument("--out", default=str(PROMO_ROOT / "assets/audio/mix-master.wav"))
    parser.add_argument("--force-vo", action="store_true", help="重新合成全部旁白")
    parser.add_argument("--vo-rms-db", type=float, default=-20.0, help="旁白有声部分的均方根目标")
    args = parser.parse_args()

    ensure_vo(args.force_vo)
    derive_custom_sfx()

    timeline_path = Path(args.timeline).resolve()
    timeline = json.loads(timeline_path.read_text(encoding="utf-8"))
    duration = float(timeline["duration_s"])
    target_lufs = float(timeline["music"].get("integrated_lufs", -14.0))
    ceiling = -1.55
    total_samples = int(round(TARGET_SR * duration))

    sfx = np.zeros((total_samples, 2), dtype=np.float64)
    cache: dict[str, np.ndarray] = {}
    for cue in timeline["cues"]:
        rel = cue["sfx"]
        if rel not in cache:
            cache[rel] = load_stereo_48k(PROMO_ROOT / rel)
        src = cache[rel]
        gain = 10.0 ** (float(cue["gain_db"]) / 20.0)
        if "slice_from_s" in cue:
            s0 = int(round(float(cue["slice_from_s"]) * TARGET_SR))
            slen = int(round(float(cue["slice_len_s"]) * TARGET_SR))
            clip = apply_micro_fade(src[s0 : min(src.shape[0], s0 + slen)], fade_ms=3.0) * gain
            place_s = float(cue["t_s"])
        else:
            clip = apply_micro_fade(src, fade_ms=2.0) * gain
            place_s = float(cue["start_s"])
        dst0 = int(round(place_s * TARGET_SR))
        dst1 = dst0 + clip.shape[0]
        c0 = max(0, -dst0)
        d0 = max(0, dst0)
        length = min(clip.shape[0] - c0, total_samples - d0)
        if length > 0:
            sfx[d0 : d0 + length] += clip[c0 : c0 + length]

    vo = np.zeros((total_samples, 2), dtype=np.float64)
    for item in timeline.get("voice", []):
        line_id = item["id"]
        audio = trim_silence(load_stereo_48k(VO_DIR / f"{line_id}.mp3"))
        audio = normalise_rms(audio, args.vo_rms_db)
        if abs(float(item.get("gain_db", 0.0))) > 1e-6:
            audio = audio * 10.0 ** (float(item["gain_db"]) / 20.0)
        dst0 = int(round(float(item["t_s"]) * TARGET_SR))
        if dst0 < 0 or dst0 + len(audio) > total_samples:
            raise RuntimeError(f"旁白 {line_id} 超出成片时长：{item['t_s']} + {len(audio) / TARGET_SR:.3f}s")
        vo[dst0 : dst0 + len(audio)] += audio
        print(f"[voice] {line_id} t={item['t_s']} 结束={dst0 / TARGET_SR + len(audio) / TARGET_SR:.3f}s")

    mix = sfx + vo
    tail_n = int(round(0.030 * TARGET_SR))
    mix[-tail_n:] *= 0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, tail_n)))[:, None]

    out_wav = Path(args.out).resolve()
    out_wav.parent.mkdir(parents=True, exist_ok=True)
    tmp_wav = out_wav.parent / "_tmp_mix.wav"
    cur = mix.copy()
    for step in range(4):
        sf.write(str(tmp_wav), cur, TARGET_SR, subtype="FLOAT")
        lufs, tp = measure_ebur128(tmp_wav)
        diff_db = target_lufs - lufs
        cur = cur * (10.0 ** (diff_db / 20.0))
        cur = true_peak_limit_stereo(cur, ceiling)
        print(f"[iter {step + 1}] pre-adjust LUFS={lufs:.2f}, TP={tp:.2f} dBTP, gain={diff_db:+.2f} dB")

    sf.write(str(out_wav), cur, TARGET_SR, subtype="PCM_24")
    tmp_wav.unlink(missing_ok=True)
    final_lufs, final_tp = measure_ebur128(out_wav)
    info = sf.info(str(out_wav))
    print(
        f"[mix-master] path={out_wav} frames={info.frames} sr={info.samplerate} "
        f"duration={info.duration:.3f}s LUFS={final_lufs:.2f} TruePeak={final_tp:.2f} dBTP"
    )
    if abs(final_lufs - target_lufs) > 0.15 or final_tp > -1.0:
        raise RuntimeError(f"Audio spec out of range: LUFS={final_lufs}, TP={final_tp}")


if __name__ == "__main__":
    main()
