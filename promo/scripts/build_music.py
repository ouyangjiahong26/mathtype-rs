#!/usr/bin/env python3
"""将 Mixkit #371 Cat Walk 剪辑为 10 小节、120.000 BPM、20.000 s 的节拍对齐配乐底轨。"""

import json
import os
import shutil
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import butter, sosfilt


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
AUDIO_DIR = PROMO_ROOT / "assets/audio"
SRC_MP3 = AUDIO_DIR / "cat-walk-src.mp3"
OUT_WAV = AUDIO_DIR / "music-bed-v2.wav"
MEASURE_JSON = AUDIO_DIR / "music-measure.json"
FFMPEG = resolve_ffmpeg()

SR = 48000
SRC_BPM = 130.000
SRC_BEAT = 60.0 / SRC_BPM
SRC_BAR = 4.0 * SRC_BEAT
SRC_PHASE = 0.028
PRE_ROLL = 0.012
XFADE = 0.008
DURATION_S = 20.0
TOTAL_SAMPLES = int(round(DURATION_S * SR))


def decode_stereo(path: Path) -> np.ndarray:
    raw = subprocess.run(
        [FFMPEG, "-v", "error", "-i", str(path), "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"],
        check=True,
        capture_output=True,
    ).stdout
    return np.frombuffer(raw, dtype=np.float32).reshape(-1, 2).copy()


def slice_src(audio: np.ndarray, start_bar: int, n_bars: int, post_pad: float = 0.0) -> np.ndarray:
    start_s = SRC_PHASE + start_bar * SRC_BAR - PRE_ROLL
    end_s = start_s + PRE_ROLL + n_bars * SRC_BAR + post_pad
    a = max(0, int(round(start_s * SR)))
    b = min(len(audio), int(round(end_s * SR)))
    return audio[a:b].copy()


def shape_interval_duck(chunk_a: np.ndarray) -> np.ndarray:
    """在 3.5～4.0 s 对应原曲 Bar 47 第 4 拍做 -18.4 dB 下潜与吸气推起，为第 3 小节大 drop 蓄力。"""
    out = chunk_a.copy()
    pre_n = int(round(PRE_ROLL * SR))
    t_duck0 = 1.750 * SRC_BAR
    t_duck1 = 2.000 * SRC_BAR
    ramp_down_end = t_duck0 + 0.025
    hold_end = 1.915 * SRC_BAR
    swell_end = t_duck1 - 0.006

    i0 = pre_n + int(round(t_duck0 * SR))
    i1 = min(len(out), pre_n + int(round(t_duck1 * SR)))
    rel_t = (np.arange(i0, i1, dtype=np.float64) - pre_n) / SR
    gain = np.ones_like(rel_t)

    m_down = rel_t < ramp_down_end
    if np.any(m_down):
        u = np.clip((rel_t[m_down] - t_duck0) / 0.025, 0.0, 1.0)
        gain[m_down] = 1.0 - 0.88 * 0.5 * (1.0 - np.cos(np.pi * u))

    m_hold = (rel_t >= ramp_down_end) & (rel_t < hold_end)
    gain[m_hold] = 0.12

    m_swell = (rel_t >= hold_end) & (rel_t < swell_end)
    if np.any(m_swell):
        u = np.clip((rel_t[m_swell] - hold_end) / max(1e-6, swell_end - hold_end), 0.0, 1.0)
        gain[m_swell] = 0.12 * ((0.72 / 0.12) ** u)

    m_snap = rel_t >= swell_end
    if np.any(m_snap):
        u = np.clip((rel_t[m_snap] - swell_end) / max(1e-6, t_duck1 - swell_end), 0.0, 1.0)
        gain[m_snap] = 0.72 + 0.28 * u

    out[i0:i1] *= gain.astype(np.float32)[:, None]
    return out


def shape_ending_tail(chunk_b: np.ndarray) -> np.ndarray:
    """保持 Bar 56 完整过渡段，将 Bar 57 塑形为首拍落地与自然多抽头余韵收束。"""
    out = chunk_b.copy()
    pre_n = int(round(PRE_ROLL * SR))
    b10_start = pre_n + int(round(SRC_BAR * SR))
    seg = out[b10_start:].copy()
    n = len(seg)
    t = np.arange(n, dtype=np.float64) / SR
    keep_t = 0.88 * SRC_BEAT
    env = np.where(t < keep_t, 1.0, np.exp(-(t - keep_t) / 0.38))
    seg *= env.astype(np.float32)[:, None]

    tail = np.zeros_like(seg)
    for delay, g in [(0.11, 0.30), (0.23, 0.18), (0.41, 0.11), (0.67, 0.06)]:
        d = int(round(delay * SR))
        if d < n:
            tail[d:] += seg[: n - d] * g
    combined = seg + tail
    fade = np.linspace(1.0, 0.0, n, dtype=np.float32) ** 2
    out[b10_start:] = combined * fade[:, None]
    return out


def measure_kicks(mono: np.ndarray, target_beats_s: list[float]) -> list[tuple[float, float]]:
    sos = butter(4, [35, 150], btype="band", fs=SR, output="sos")
    low = sosfilt(sos, mono.astype(np.float64))
    win = max(1, int(round(0.004 * SR)))
    env = np.sqrt(np.convolve(low ** 2, np.ones(win) / win, mode="same"))

    found = []
    search_rad = 0.055
    for bt in target_beats_s:
        a = max(0, int(round((bt - search_rad) * SR)))
        b = min(len(env), int(round((bt + search_rad) * SR)))
        seg = env[a:b]
        if len(seg) < 10:
            continue
        pk_idx = int(np.argmax(seg))
        pk = float(seg[pk_idx])
        if pk < 1e-5:
            continue
        pre = seg[: pk_idx + 1]
        below = np.where(pre < pk * 0.20)[0]
        start_i = int(below[-1] + 1) if len(below) else 0
        t_start = (a + start_i) / SR
        found.append((bt, t_start - bt))
    return found


def rms_db(audio: np.ndarray, t0: float, t1: float) -> float:
    a = max(0, int(round(t0 * SR)))
    b = min(len(audio), int(round(t1 * SR)))
    seg = audio[a:b]
    val = float(np.sqrt(np.mean(seg.astype(np.float64) ** 2) + 1e-12))
    return float(20.0 * np.log10(val + 1e-12))


def main() -> None:
    audio = decode_stereo(SRC_MP3)

    # Chunk A: Bars 46..53 (8 bars), Chunk B: Bars 56..57 (2 bars)
    chunk_a = shape_interval_duck(slice_src(audio, 46, 8, post_pad=XFADE))
    chunk_b = shape_ending_tail(slice_src(audio, 56, 2, post_pad=0.0))

    pre_n = int(round(PRE_ROLL * SR))
    xf_n = int(round(XFADE * SR))
    slot8_n = int(round(8.0 * SRC_BAR * SR))
    slot10_n = int(round(10.0 * SRC_BAR * SR))

    total_src = pre_n + slot10_n + xf_n + 4096
    buf = np.zeros((total_src, 2), dtype=np.float32)

    # Place Chunk A so Bar 46 downbeat sits at index pre_n
    chunk_a_f = chunk_a.copy()
    chunk_a_f[-xf_n:] *= np.linspace(1.0, 0.0, xf_n, dtype=np.float32)[:, None]
    buf[: len(chunk_a_f)] += chunk_a_f

    # Place Chunk B so Bar 56 downbeat aligns at pre_n + slot8_n
    # Start Chunk B xf_n inside its PRE_ROLL? No: Chunk B already begins PRE_ROLL before Bar 56.
    # Crossfade the last XFADE of Chunk A into [PRE_ROLL - XFADE : PRE_ROLL] of Chunk B,
    # Wait: Chunk B's index pre_n is Bar 56 downbeat. Its tail [pre_n - xf_n : pre_n] covers the XFADE window!
    b_place_start = slot8_n  # buf index corresponding to chunk_b[0] (which is PRE_ROLL before Bar 56)
    chunk_b_f = chunk_b.copy()
    # Fade in only across [pre_n - xf_n : pre_n] and zero before pre_n - xf_n so pre_n stays exact.
    keep_from = pre_n - xf_n
    if keep_from > 0:
        chunk_b_f[:keep_from] = 0.0
    chunk_b_f[keep_from:pre_n] *= np.linspace(0.0, 1.0, xf_n, dtype=np.float32)[:, None]
    buf[b_place_start : b_place_start + len(chunk_b_f)] += chunk_b_f

    edit_src = buf[pre_n : pre_n + slot10_n].copy()

    raw_src = AUDIO_DIR / "_tmp_catwalk_130.wav"
    stretched_wav = AUDIO_DIR / "_tmp_catwalk_120.wav"
    exact_wav = AUDIO_DIR / "_tmp_catwalk_120_cal.wav"
    sf.write(str(raw_src), edit_src, SR, subtype="FLOAT")

    ratio = 120.0 / SRC_BPM
    subprocess.run(
        [
            FFMPEG, "-v", "error", "-y", "-i", str(raw_src),
            "-af", f"rubberband=tempo={ratio:.9f}:pitchq=quality:transients=crisp",
            "-ar", str(SR), str(stretched_wav),
        ],
        check=True,
    )

    y_st, _ = sf.read(str(stretched_wav), dtype="float32", always_2d=True)
    groove_beats = [4.0 + 0.5 * i for i in range(24)] + [18.0]
    found_pre = measure_kicks(y_st.mean(axis=1), groove_beats)
    med_off = float(np.median([o for _, o in found_pre])) if found_pre else 0.0
    print(f"[pre-cal] detected={len(found_pre)} beats, median_offset={med_off*1000:+.2f} ms")

    if abs(med_off) > 0.002:
        shift_n = int(round(med_off * SR))
        if shift_n > 0:
            y_st = np.concatenate([y_st[shift_n:], np.zeros((shift_n, 2), dtype=np.float32)], axis=0)
        elif shift_n < 0:
            pad_n = -shift_n
            y_st = np.concatenate([np.zeros((pad_n, 2), dtype=np.float32), y_st], axis=0)

    if len(y_st) >= TOTAL_SAMPLES:
        y_cal = y_st[:TOTAL_SAMPLES].copy()
    else:
        y_cal = np.concatenate([y_st, np.zeros((TOTAL_SAMPLES - len(y_st), 2), dtype=np.float32)], axis=0)

    fi = int(round(0.004 * SR))
    fo = int(round(0.030 * SR))
    y_cal[:fi] *= np.linspace(0.0, 1.0, fi, dtype=np.float32)[:, None]
    y_cal[-fo:] *= np.linspace(1.0, 0.0, fo, dtype=np.float32)[:, None]

    sf.write(str(exact_wav), y_cal, SR, subtype="FLOAT")

    subprocess.run(
        [
            FFMPEG, "-v", "error", "-y", "-i", str(exact_wav),
            "-af", "loudnorm=I=-16:TP=-1.5:LRA=9",
            "-ar", str(SR), "-c:a", "pcm_s24le", str(OUT_WAV),
        ],
        check=True,
    )

    for tmp in (raw_src, stretched_wav, exact_wav):
        tmp.unlink(missing_ok=True)

    final_y, final_sr = sf.read(str(OUT_WAV), dtype="float32", always_2d=True)
    assert final_sr == SR and len(final_y) == TOTAL_SAMPLES, (final_sr, len(final_y))

    found_post = measure_kicks(final_y.mean(axis=1), groove_beats)
    offs = [o for _, o in found_post]
    med_ms = float(np.median(offs) * 1000.0)
    max_abs_ms = float(np.max(np.abs(offs)) * 1000.0)

    bars_rms = {f"bar_{i+1}": round(rms_db(final_y, i * 2.0, (i + 1) * 2.0), 2) for i in range(10)}
    beat7_rms = round(rms_db(final_y, 3.5, 4.0), 2)
    bar2_head_rms = round(rms_db(final_y, 2.0, 3.5), 2)
    drop_jump_db = round(bars_rms["bar_3"] - bars_rms["bar_2"], 2)
    interval_dip_db = round(bars_rms["bar_3"] - beat7_rms, 2)

    report = {
        "file": str(OUT_WAV.relative_to(PROMO_ROOT)),
        "source": "cat-walk.mp3 (Mixkit #371, Arulo)",
        "duration_s": round(len(final_y) / SR, 4),
        "frames": len(final_y),
        "sample_rate": SR,
        "bpm": 120.0,
        "beat_s": 0.5,
        "bar_s": 2.0,
        "calibration_shift_ms": round(-med_off * 1000.0, 2),
        "beats_checked": len(groove_beats),
        "beats_detected": len(found_post),
        "median_onset_offset_ms": round(med_ms, 2),
        "max_abs_offset_ms": round(max_abs_ms, 2),
        "bars_rms_db": bars_rms,
        "bar_2_head_2p0_3p5_rms_db": bar2_head_rms,
        "beat_7_interval_3p5_4p0_rms_db": beat7_rms,
        "drop_jump_db": drop_jump_db,
        "interval_dip_db": interval_dip_db,
    }
    MEASURE_JSON.write_text(
        json.dumps({"report": report, "beats": [[t, round(o * 1000, 2)] for t, o in found_post]}, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps(report, ensure_ascii=False, indent=2))

    if abs(med_ms) > 5.0 or max_abs_ms > 15.0:
        raise RuntimeError(f"Onset grid out of spec: median={med_ms:.2f}ms max_abs={max_abs_ms:.2f}ms")
    if drop_jump_db < 5.5 or interval_dip_db < 10.0:
        raise RuntimeError(f"Dynamic contrast too small: drop_jump={drop_jump_db}dB interval_dip={interval_dip_db}dB")


if __name__ == "__main__":
    main()
