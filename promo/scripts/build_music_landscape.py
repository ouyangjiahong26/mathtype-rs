#!/usr/bin/env python3
"""把 Mixkit #132《Hazy After Hours》剪成 20.00 s、120 BPM 的横屏底轨。

源曲 122.3 BPM，选段从 11.075 s 起，拉伸到 120 BPM 后 15.0 s 的抬升正好落在
成片 4.0 s。3.5～4.0 s 做一个 -10 dB 的呼吸口，17.8 s 后收尾，避免盖住结尾重音。
"""

import json
import os
import re
import shutil
import subprocess
from pathlib import Path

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
AUDIO_DIR = PROMO_ROOT / "assets/audio"
SRC_MP3 = AUDIO_DIR / "hazy-after-hours-src.mp3"
OUT_WAV = AUDIO_DIR / "music-bed-landscape.wav"
REPORT_JSON = AUDIO_DIR / "music-measure-landscape.json"
FFMPEG = resolve_ffmpeg()

SR = 48000
SOURCE_BPM = 122.3
TARGET_BPM = 120.0
DURATION_S = 20.0
TOTAL_SAMPLES = int(round(DURATION_S * SR))
LIFT_SOURCE_S = 15.0
LIFT_TARGET_S = 4.0
TEMPO_RATIO = TARGET_BPM / SOURCE_BPM
SOURCE_START_S = LIFT_SOURCE_S - LIFT_TARGET_S * TEMPO_RATIO
SOURCE_DURATION_S = DURATION_S * TEMPO_RATIO


def decode_source() -> np.ndarray:
    raw = subprocess.run(
        [
            FFMPEG, "-v", "error",
            "-ss", f"{SOURCE_START_S:.6f}",
            "-t", f"{SOURCE_DURATION_S:.6f}",
            "-i", str(SRC_MP3),
            "-ac", "2", "-ar", str(SR),
            "-f", "f32le", "-",
        ],
        check=True,
        capture_output=True,
    ).stdout
    return np.frombuffer(raw, dtype=np.float32).reshape(-1, 2).astype(np.float64)


def shape(audio: np.ndarray) -> np.ndarray:
    n = len(audio)
    t = np.arange(n, dtype=np.float64) / SR
    env = np.ones(n, dtype=np.float64)

    # 3.5～4.0 s 的呼吸口，中心压到约 -10 dB。
    a, b = 3.5, 4.0
    mask = (t >= a) & (t < b)
    u = (t[mask] - a) / (b - a)
    env[mask] = 0.32 + 0.68 * (0.5 + 0.5 * np.cos(2.0 * np.pi * u))

    # 16～18 s 轻收，17.8 s 后淡出，给 18.0 s 的结尾重音让位。
    mask = (t >= 16.0) & (t < 18.0)
    env[mask] *= 1.0 - 0.25 * (t[mask] - 16.0) / 2.0
    mask = t >= 17.8
    u = np.clip((t[mask] - 17.8) / (DURATION_S - 17.8), 0.0, 1.0)
    env[mask] *= (1.0 - u) ** 2

    # 首尾各做极短淡入淡出，避免波形截断声。
    fi = int(round(0.004 * SR))
    fo = int(round(0.030 * SR))
    env[:fi] *= np.linspace(0.0, 1.0, fi)
    env[-fo:] *= np.linspace(1.0, 0.0, fo)

    return audio * env[:, None]


def measure_ebur128(path: Path) -> tuple[float, float]:
    proc = subprocess.run(
        [FFMPEG, "-hide_banner", "-nostats", "-i", str(path), "-af", "ebur128=peak=true", "-f", "null", "-"],
        capture_output=True,
        text=True,
        check=True,
    )
    m_i = re.findall(r"I:\s*([-\d.]+)\s*LUFS", proc.stderr)
    m_tp = re.findall(r"Peak:\s*([-\d.]+)\s*dBFS", proc.stderr)
    if not m_i or not m_tp:
        raise RuntimeError(f"ebur128 parse failed:\n{proc.stderr[-1200:]}")
    return float(m_i[-1]), float(m_tp[-1])


def main() -> None:
    src = decode_source()

    raw_wav = AUDIO_DIR / "_tmp_hazy_122.wav"
    stretched_wav = AUDIO_DIR / "_tmp_hazy_120.wav"
    shaped_wav = AUDIO_DIR / "_tmp_hazy_shaped.wav"
    sf.write(str(raw_wav), src, SR, subtype="FLOAT")

    subprocess.run(
        [
            FFMPEG, "-v", "error", "-y", "-i", str(raw_wav),
            "-af", f"rubberband=tempo={TEMPO_RATIO:.9f}:pitchq=quality:transients=crisp",
            "-ar", str(SR), str(stretched_wav),
        ],
        check=True,
    )

    y, sr = sf.read(str(stretched_wav), dtype="float64", always_2d=True)
    if sr != SR:
        raise RuntimeError(f"unexpected sample rate: {sr}")
    if len(y) < TOTAL_SAMPLES:
        y = np.pad(y, ((0, TOTAL_SAMPLES - len(y)), (0, 0)))
    else:
        y = y[:TOTAL_SAMPLES].copy()

    shaped = shape(y)
    sf.write(str(shaped_wav), shaped, SR, subtype="PCM_24")

    subprocess.run(
        [
            FFMPEG, "-v", "error", "-y", "-i", str(shaped_wav),
            "-af", "loudnorm=I=-16:TP=-1.5:LRA=9",
            "-ar", str(SR), "-c:a", "pcm_s24le", str(OUT_WAV),
        ],
        check=True,
    )

    lufs, tp = measure_ebur128(OUT_WAV)
    report = {
        "file": str(OUT_WAV.relative_to(PROMO_ROOT)),
        "source": "hazy-after-hours.mp3 (Mixkit #132, Alejandro Magaña)",
        "source_bpm": SOURCE_BPM,
        "target_bpm": TARGET_BPM,
        "source_start_s": round(SOURCE_START_S, 6),
        "source_duration_s": round(SOURCE_DURATION_S, 6),
        "duration_s": DURATION_S,
        "integrated_lufs": round(lufs, 2),
        "true_peak_dbtp": round(tp, 2),
        "lift_source_s": LIFT_SOURCE_S,
        "lift_target_s": LIFT_TARGET_S,
    }
    REPORT_JSON.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    for path in (raw_wav, stretched_wav, shaped_wav):
        path.unlink(missing_ok=True)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
