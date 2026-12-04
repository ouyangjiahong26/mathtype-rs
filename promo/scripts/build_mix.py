#!/usr/bin/env python3
"""派生宣传片专用拟音并合成全片混音，归一到 -14.0 LUFS、真峰值低于 -1.0 dBTP。"""

import argparse
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

import librosa
import numpy as np
import soundfile as sf


def resolve_ffmpeg() -> str:
    if os.environ.get("FFMPEG_BIN"):
        return os.environ["FFMPEG_BIN"]
    try:
        import imageio_ffmpeg

        return imageio_ffmpeg.get_ffmpeg_exe()
    except Exception:
        return shutil.which("ffmpeg") or "ffmpeg"


SCRIPTS_DIR = Path(__file__).resolve().parent
PROMO_ROOT = SCRIPTS_DIR.parent
ASSETS_DIR = PROMO_ROOT / "assets"
SFX_DIR = ASSETS_DIR / "audio/sfx"
FFMPEG_BIN = resolve_ffmpeg()
OUT_WAV = ASSETS_DIR / "audio/mix-master.wav"
TIMELINE_PATH = PROMO_ROOT / "timeline.json"

TARGET_SR = 48000
DURATION_S = 20.0
TARGET_LUFS = -14.0
CEILING_DBTP = -1.55


def load_stereo_48k(path: Path) -> np.ndarray:
    data, sr = sf.read(str(path), dtype="float64", always_2d=True)
    if sr != TARGET_SR:
        chans = [
            librosa.resample(data[:, c], orig_sr=sr, target_sr=TARGET_SR)
            for c in range(data.shape[1])
        ]
        data = np.stack(chans, axis=1)
    if data.shape[1] == 1:
        data = np.repeat(data, 2, axis=1)
    elif data.shape[1] > 2:
        data = data[:, :2]
    return data


def ffmpeg_filter_stereo(src_path: Path, af: str) -> np.ndarray:
    raw = subprocess.run(
        [
            str(FFMPEG_BIN),
            "-v", "error",
            "-i", str(src_path),
            "-af", af,
            "-ac", "2",
            "-ar", str(TARGET_SR),
            "-f", "f32le",
            "-",
        ],
        capture_output=True,
        check=True,
    ).stdout
    return np.frombuffer(raw, dtype=np.float32).reshape(-1, 2).astype(np.float64)


def envelope(x: np.ndarray) -> np.ndarray:
    m = np.abs(x).max(axis=1)
    k = max(1, int(0.005 * TARGET_SR))
    return np.convolve(m, np.ones(k) / k, mode="same")


def normalise_peak(x: np.ndarray, peak_db: float = -6.0) -> np.ndarray:
    peak = float(np.abs(x).max())
    if peak < 1e-12:
        raise RuntimeError("Derived SFX is silent")
    return x / peak * (10.0 ** (peak_db / 20.0))


def apply_micro_fade(clip: np.ndarray, fade_ms: float) -> np.ndarray:
    out = clip.copy()
    n = out.shape[0]
    f = min(int(round(TARGET_SR * fade_ms / 1000.0)), n // 2)
    if f > 1:
        ramp = 0.5 * (1.0 - np.cos(np.linspace(0.0, np.pi, f)))[:, None]
        out[:f] *= ramp
        out[-f:] *= ramp[::-1]
    return out


def derive_custom_sfx() -> dict[str, dict]:
    """从 Mixkit 音效派生 muted-click.wav 与 paper-land.wav 并测量峰值偏移。"""
    SFX_DIR.mkdir(parents=True, exist_ok=True)
    derived_info = {}

    # 1. muted-click.wav：ui-click.wav 做 900 Hz 低通，裁至 45 ms 并加包络淡出，归一到 -6 dBFS
    mc = ffmpeg_filter_stereo(SFX_DIR / "ui-click.wav", "lowpass=f=900")
    mc_len = min(len(mc), int(round(0.045 * TARGET_SR)))
    mc = mc[:mc_len].copy()
    fade_in = min(int(round(0.002 * TARGET_SR)), mc_len // 4)
    if fade_in > 1:
        mc[:fade_in] *= np.linspace(0.0, 1.0, fade_in)[:, None]
    decay_start = int(round(0.012 * TARGET_SR))
    if mc_len > decay_start:
        t_tail = np.linspace(0.0, 1.0, mc_len - decay_start)[:, None]
        mc[decay_start:] *= 0.5 * (1.0 + np.cos(np.pi * t_tail))
    mc = normalise_peak(mc, -6.0)
    mc_path = SFX_DIR / "muted-click.wav"
    sf.write(str(mc_path), mc, TARGET_SR, subtype="PCM_24")
    mc_peak = float(np.argmax(envelope(mc)) / TARGET_SR)
    derived_info["muted-click"] = {
        "file": str(mc_path.relative_to(PROMO_ROOT)),
        "duration_s": round(len(mc) / TARGET_SR, 4),
        "peak_offset_s": round(mc_peak, 4),
    }

    # 2. paper-land.wav：sub-impact.wav 120-1400 Hz 带通，取峰值前后 140 ms 并做柔和指数衰减，归一到 -6 dBFS
    pl_full = ffmpeg_filter_stereo(SFX_DIR / "sub-impact.wav", "highpass=f=120,lowpass=f=1400")
    pl_env = envelope(pl_full)
    pk_idx = int(np.argmax(pl_env))
    win_len = int(round(0.140 * TARGET_SR))
    s0 = max(0, pk_idx - int(round(0.015 * TARGET_SR)))
    s1 = min(len(pl_full), s0 + win_len)
    pl = pl_full[s0:s1].copy()
    t_rel = np.arange(len(pl), dtype=np.float64)[:, None] / TARGET_SR
    pl *= np.exp(-t_rel / 0.042)
    pl = apply_micro_fade(pl, fade_ms=3.0)
    tail_f = min(int(round(0.025 * TARGET_SR)), len(pl) // 2)
    if tail_f > 1:
        pl[-tail_f:] *= 0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, tail_f)))[:, None]
    pl = normalise_peak(pl, -6.0)
    pl_path = SFX_DIR / "paper-land.wav"
    sf.write(str(pl_path), pl, TARGET_SR, subtype="PCM_24")
    pl_peak = float(np.argmax(envelope(pl)) / TARGET_SR)
    derived_info["paper-land"] = {
        "file": str(pl_path.relative_to(PROMO_ROOT)),
        "duration_s": round(len(pl) / TARGET_SR, 4),
        "peak_offset_s": round(pl_peak, 4),
    }

    for k, v in derived_info.items():
        print(f"[derived sfx] {k}: dur={v['duration_s']}s peak_offset={v['peak_offset_s']}s -> {v['file']}")
    return derived_info


def measure_ebur128(wav_path: Path) -> tuple[float, float]:
    cmd = [
        str(FFMPEG_BIN),
        "-hide_banner",
        "-nostats",
        "-i",
        str(wav_path),
        "-af",
        "ebur128=peak=true",
        "-f",
        "null",
        "-",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
    log = proc.stderr
    m_i = re.findall(r"I:\s*([-\d.]+)\s*LUFS", log)
    m_tp = re.findall(r"Peak:\s*([-\d.]+)\s*dBFS", log)
    if not m_i or not m_tp:
        raise RuntimeError(f"ebur128 parse failed:\n{log[-1200:]}")
    return float(m_i[-1]), float(m_tp[-1])


def true_peak_limit_stereo(audio: np.ndarray, ceiling_db: float) -> np.ndarray:
    ceiling = 10.0 ** (ceiling_db / 20.0)
    up_l = librosa.resample(audio[:, 0], orig_sr=TARGET_SR, target_sr=TARGET_SR * 4)
    up_r = librosa.resample(audio[:, 1], orig_sr=TARGET_SR, target_sr=TARGET_SR * 4)
    up_env = np.maximum(np.abs(up_l), np.abs(up_r))
    env = up_env.reshape(-1, 4).max(axis=1)
    if env.shape[0] > audio.shape[0]:
        env = env[: audio.shape[0]]
    elif env.shape[0] < audio.shape[0]:
        env = np.pad(env, (0, audio.shape[0] - env.shape[0]), mode="edge")

    needed_gain = np.minimum(1.0, ceiling / np.maximum(env, 1e-12))

    lookahead = int(round(0.003 * TARGET_SR))
    shifted = np.ones_like(needed_gain)
    shifted[:-lookahead] = np.minimum(needed_gain[:-lookahead], needed_gain[lookahead:])
    for d in range(1, lookahead):
        shifted[:-d] = np.minimum(shifted[:-d], needed_gain[d:])

    attack_coeff = np.exp(-1.0 / max(1, int(0.0015 * TARGET_SR)))
    release_coeff = np.exp(-1.0 / max(1, int(0.045 * TARGET_SR)))
    smooth = np.ones_like(shifted)
    g = 1.0
    for i in range(shifted.shape[0]):
        target = shifted[i]
        if target < g:
            g = attack_coeff * g + (1.0 - attack_coeff) * target
        else:
            g = release_coeff * g + (1.0 - release_coeff) * target
        smooth[i] = g

    return audio * smooth[:, None]


def main() -> None:
    parser = argparse.ArgumentParser(description="合成宣传片混音，可指定时间线、底轨、时长与输出路径。")
    parser.add_argument("--timeline", default=str(TIMELINE_PATH), help="时间线 JSON")
    parser.add_argument("--duration", type=float, default=DURATION_S, help="成片时长，秒")
    parser.add_argument("--music", default="", help="底轨 wav，none 表示无底轨，默认取时间线的 music.file")
    parser.add_argument("--out", default="", help="输出 wav，默认 assets/audio/mix-master.wav")
    parser.add_argument("--lufs", type=float, default=TARGET_LUFS, help="目标整合响度")
    parser.add_argument("--ceiling-dbtp", type=float, default=CEILING_DBTP, help="真峰值上限")
    args = parser.parse_args()

    derived = derive_custom_sfx()
    timeline_path = Path(args.timeline).resolve()
    timeline = json.loads(timeline_path.read_text(encoding="utf-8"))
    duration = float(args.duration)
    total_samples = int(round(TARGET_SR * duration))
    target_lufs = float(args.lufs)
    ceiling = float(args.ceiling_dbtp)
    music_arg = args.music.strip().lower()
    out_wav = Path(args.out).resolve() if args.out else OUT_WAV
    out_wav.parent.mkdir(parents=True, exist_ok=True)

    # 把新派生音效实测的峰值偏移回填进 timeline.json 的 start_s，确保峰值对齐目标事件时刻。
    updated = False
    for cue in timeline["cues"]:
        if cue["sfx"].endswith("muted-click.wav"):
            pk = derived["muted-click"]["peak_offset_s"]
            new_start = round(float(cue["t_s"]) - pk, 4)
            if cue.get("start_s") != new_start:
                cue["start_s"] = new_start
                updated = True
        elif cue["sfx"].endswith("paper-land.wav"):
            pk = derived["paper-land"]["peak_offset_s"]
            new_start = round(float(cue["t_s"]) - pk, 4)
            if cue.get("start_s") != new_start:
                cue["start_s"] = new_start
                updated = True
    if updated:
        timeline_path.write_text(json.dumps(timeline, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    if music_arg == "none" or (not args.music and not timeline["music"].get("file")):
        bed = np.zeros((total_samples, 2), dtype=np.float64)
        music_label = "none"
    else:
        music_path = Path(args.music).resolve() if args.music else (PROMO_ROOT / timeline["music"]["file"])
        bed = load_stereo_48k(music_path)
        music_label = str(music_path)
        if bed.shape[0] < total_samples:
            bed = np.pad(bed, ((0, total_samples - bed.shape[0]), (0, 0)))
        else:
            bed = bed[:total_samples].copy()

    mix = bed.copy()
    sfx_cache: dict[str, np.ndarray] = {}

    for cue in timeline["cues"]:
        rel_path = cue["sfx"]
        if rel_path not in sfx_cache:
            sfx_cache[rel_path] = load_stereo_48k(PROMO_ROOT / rel_path)
        src = sfx_cache[rel_path]
        gain = 10.0 ** (float(cue["gain_db"]) / 20.0)

        if "slice_from_s" in cue:
            s0 = int(round(float(cue["slice_from_s"]) * TARGET_SR))
            slen = int(round(float(cue["slice_len_s"]) * TARGET_SR))
            clip = src[s0 : min(src.shape[0], s0 + slen)]
            clip = apply_micro_fade(clip, fade_ms=3.0) * gain
            place_s = float(cue["t_s"])
        else:
            clip = apply_micro_fade(src, fade_ms=2.0) * gain
            place_s = float(cue["start_s"])

        dst0 = int(round(place_s * TARGET_SR))
        dst1 = dst0 + clip.shape[0]
        if dst1 <= 0 or dst0 >= total_samples:
            continue
        c0 = max(0, -dst0)
        d0 = max(0, dst0)
        length = min(clip.shape[0] - c0, total_samples - d0)
        if length > 0:
            mix[d0 : d0 + length] += clip[c0 : c0 + length]

    # 尾部 30 ms 微淡出确保末尾采样归零无截断声
    tail_n = int(round(0.030 * TARGET_SR))
    tail_ramp = 0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, tail_n)))[:, None]
    mix[-tail_n:] *= tail_ramp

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
        f"[mix-master] path={out_wav} music={music_label} frames={info.frames} sr={info.samplerate} "
        f"duration={info.duration:.3f}s LUFS={final_lufs:.2f} TruePeak={final_tp:.2f} dBTP"
    )
    if abs(final_lufs - target_lufs) > 0.15 or final_tp > -1.0:
        raise RuntimeError(f"Audio spec out of range: LUFS={final_lufs}, TP={final_tp}")


if __name__ == "__main__":
    main()
