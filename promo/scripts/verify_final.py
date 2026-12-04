#!/usr/bin/env python3
"""对最终交付成片 mathtype-rs-promo.mp4 执行全项指标、解码、响度、首末帧与五处切点前后帧核验。"""

import math
import os
import re
import shutil
import struct
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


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
FFMPEG_BIN = resolve_ffmpeg()
FONT_PATH = PROMO_ROOT / "assets/fonts/JetBrainsMono-Variable.ttf"


def inspect_mp4_atoms(mp4_path: Path) -> tuple[list[str], list[dict]]:
    data = mp4_path.read_bytes()
    top_boxes: list[str] = []
    tracks: list[dict] = []

    def walk(buf: bytes, start: int, end: int, depth: int, cur_track: dict | None = None) -> None:
        pos = start
        while pos + 8 <= end:
            size, btype_raw = struct.unpack(">I4s", buf[pos : pos + 8])
            btype = btype_raw.decode("latin1", errors="replace")
            hdr = 8
            if size == 1:
                size = struct.unpack(">Q", buf[pos + 8 : pos + 16])[0]
                hdr = 16
            elif size == 0:
                size = end - pos
            box_end = min(end, pos + size)
            payload = pos + hdr

            if depth == 0:
                top_boxes.append(btype)

            if btype == "trak":
                tinfo: dict = {}
                tracks.append(tinfo)
                walk(buf, payload, box_end, depth + 1, tinfo)
            elif btype in ("moov", "mdia", "minf", "stbl"):
                walk(buf, payload, box_end, depth + 1, cur_track)
            elif btype == "hdlr" and cur_track is not None and payload + 12 <= box_end:
                cur_track["handler"] = buf[payload + 8 : payload + 12].decode("latin1")
            elif btype == "tkhd" and cur_track is not None:
                ver = buf[payload]
                off = payload + (32 if ver == 1 else 20)
                if off + 64 <= box_end:
                    w_fixed, h_fixed = struct.unpack(">II", buf[box_end - 8 : box_end])
                    cur_track["width"] = w_fixed >> 16
                    cur_track["height"] = h_fixed >> 16
            elif btype == "mdhd" and cur_track is not None:
                ver = buf[payload]
                if ver == 0 and payload + 20 <= box_end:
                    ts, dur = struct.unpack(">II", buf[payload + 12 : payload + 20])
                else:
                    ts, dur = struct.unpack(">IQ", buf[payload + 20 : payload + 32])
                cur_track["timescale"] = ts
                cur_track["duration_units"] = dur
                cur_track["duration_s"] = dur / ts if ts else 0.0
            elif btype == "stsz" and cur_track is not None and payload + 12 <= box_end:
                _, count = struct.unpack(">II", buf[payload + 4 : payload + 12])
                cur_track["sample_count"] = count

            pos = box_end

    walk(data, 0, len(data), 0)
    return top_boxes, tracks


def extract_frame_by_index(mp4_path: Path, frame_idx: int, out_png: Path) -> None:
    subprocess.run(
        [
            str(FFMPEG_BIN),
            "-y",
            "-v",
            "error",
            "-i",
            str(mp4_path),
            "-vf",
            f"select='eq(n\\,{frame_idx})'",
            "-frames:v",
            "1",
            str(out_png),
        ],
        check=True,
    )


def main() -> None:
    final_dir = PROMO_ROOT / "dist"
    mp4_path = final_dir / "mathtype-rs-promo.mp4"
    poster_path = final_dir / "brag.jpg"
    copy_path = final_dir / "share-copy.txt"
    qa_dir = PROMO_ROOT / "out/qa"
    qa_dir.mkdir(parents=True, exist_ok=True)

    for req in (mp4_path, poster_path, copy_path):
        if not req.is_file():
            raise FileNotFoundError(f"Missing required deliverable: {req}")

    # 1. 流头信息与 MP4 盒子核验
    info_proc = subprocess.run(
        [str(FFMPEG_BIN), "-hide_banner", "-i", str(mp4_path)],
        capture_output=True,
        text=True,
    )
    print("=== 1. FFmpeg Stream Header ===")
    print(info_proc.stderr.strip())

    top_boxes, tracks = inspect_mp4_atoms(mp4_path)
    faststart_ok = "moov" in top_boxes and "mdat" in top_boxes and top_boxes.index("moov") < top_boxes.index("mdat")
    print("=== 2. MP4 Atoms & Faststart ===")
    print(f"Top-level boxes: {top_boxes} (faststart={faststart_ok})")
    for idx, tr in enumerate(tracks):
        print(f"Track #{idx}: {tr}")

    # 2. 完整解码检查与实际解码视频总帧数统计
    dec_proc = subprocess.run(
        [str(FFMPEG_BIN), "-v", "error", "-stats", "-i", str(mp4_path), "-f", "null", "-"],
        capture_output=True,
        text=True,
    )
    frame_matches = re.findall(r"frame=\s*(\d+)", dec_proc.stderr)
    decoded_frames = int(frame_matches[-1]) if frame_matches else -1
    err_only = subprocess.run(
        [str(FFMPEG_BIN), "-v", "error", "-i", str(mp4_path), "-f", "null", "-"],
        capture_output=True,
        text=True,
    )
    print("=== 3. Full Decode Check ===")
    print(f"exit={err_only.returncode}, error_bytes={len(err_only.stderr)}, decoded_video_frames={decoded_frames}")
    if err_only.returncode != 0 or err_only.stderr.strip() or decoded_frames != 1200:
        raise RuntimeError(f"Decode check failed: decoded={decoded_frames}, err={err_only.stderr}")

    # 3. EBU R128 响度与真峰值实测
    ebu_proc = subprocess.run(
        [
            str(FFMPEG_BIN),
            "-hide_banner",
            "-nostats",
            "-i",
            str(mp4_path),
            "-af",
            "ebur128=peak=true",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    m_i = re.findall(r"I:\s*([-\d.]+)\s*LUFS", ebu_proc.stderr)
    m_lra = re.findall(r"LRA:\s*([-\d.]+)\s*LU", ebu_proc.stderr)
    m_tp = re.findall(r"Peak:\s*([-\d.]+)\s*dBFS", ebu_proc.stderr)
    print("=== 4. EBU R128 Loudness (Muxed MP4) ===")
    print(f"Integrated={m_i[-1]} LUFS, LRA={m_lra[-1]} LU, TruePeak={m_tp[-1]} dBTP")

    # 4. 首帧封面验证、第 1 帧验证、末帧纯黑验证
    f0_png = qa_dir / "frame-0000-poster.png"
    f1_png = qa_dir / "frame-0001-start.png"
    flast_png = qa_dir / "frame-1199-end.png"
    extract_frame_by_index(mp4_path, 0, f0_png)
    extract_frame_by_index(mp4_path, 1, f1_png)
    extract_frame_by_index(mp4_path, 1199, flast_png)

    poster_arr = np.array(Image.open(poster_path).convert("RGB"), dtype=np.float64)
    f0_arr = np.array(Image.open(f0_png).convert("RGB"), dtype=np.float64)
    f1_arr = np.array(Image.open(f1_png).convert("RGB"), dtype=np.float64)
    flast_arr = np.array(Image.open(flast_png).convert("RGB"), dtype=np.uint8)

    mae_f0 = float(np.abs(f0_arr - poster_arr).mean())
    mse_f0 = float(np.mean((f0_arr - poster_arr) ** 2))
    psnr_f0 = 99.0 if mse_f0 < 1e-9 else 10.0 * math.log10((255.0 ** 2) / mse_f0)
    mae_f1 = float(np.abs(f1_arr - poster_arr).mean())

    print("=== 5. First Frame Poster & Last Frame Black Check ===")
    print(f"Frame 0 vs brag.jpg: MAE={mae_f0:.3f}/255, PSNR={psnr_f0:.2f} dB (Frame 1 vs brag.jpg MAE={mae_f1:.3f})")
    print(
        f"Frame 1199 (last frame) RGB stats: min={int(flast_arr.min())}, "
        f"max={int(flast_arr.max())}, mean={float(flast_arr.mean()):.4f}"
    )

    # 5. 抽取 4.0 s、7.0 s、9.0 s、11.0 s、18.0 s 前后各 1 帧（N-1、N、N+1）
    cut_times = [4.0, 7.0, 9.0, 11.0, 18.0]
    extracted_triplets: list[tuple[float, list[tuple[int, Path]]]] = []
    for ct in cut_times:
        center_n = int(round(ct * 60))
        triplet: list[tuple[int, Path]] = []
        for n in (center_n - 1, center_n, center_n + 1):
            p = qa_dir / f"cut-{ct:04.1f}s-f{n:04d}.png"
            extract_frame_by_index(mp4_path, n, p)
            triplet.append((n, p))
        extracted_triplets.append((ct, triplet))
        print(f"[cut-extract] t={ct:.1f}s -> frames {[x[0] for x in triplet]}")

    # 拼接首末帧与五处切点三连帧总览图供直观审看
    cols = 3
    rows = 1 + len(extracted_triplets)
    cw, ch, lh, pad = 270, 480, 48, 18
    sheet = Image.new("RGB", (pad + cols * (cw + pad), pad + rows * (ch + lh + pad)), (14, 14, 20))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype(str(FONT_PATH), 15)

    special_row = [
        (0, f0_png, "f=0000 t=0.000s (brag.jpg)"),
        (1, f1_png, "f=0001 t=0.017s (bar 1 start)"),
        (1199, flast_png, "f=1199 t=19.983s (pure black)")
    ]
    for c_idx, (_, img_p, label) in enumerate(special_row):
        x0 = pad + c_idx * (cw + pad)
        y0 = pad
        thumb = Image.open(img_p).convert("RGB").resize((cw, ch), Image.Resampling.LANCZOS)
        sheet.paste(thumb, (x0, y0))
        draw.rectangle([x0 - 1, y0 - 1, x0 + cw, y0 + ch], outline=(167, 139, 250), width=1)
        draw.text((x0 + 4, y0 + ch + 12), label, fill=(245, 245, 247), font=font)

    for r_idx, (ct, triplet) in enumerate(extracted_triplets, start=1):
        for c_idx, (n, img_p) in enumerate(triplet):
            x0 = pad + c_idx * (cw + pad)
            y0 = pad + r_idx * (ch + lh + pad)
            thumb = Image.open(img_p).convert("RGB").resize((cw, ch), Image.Resampling.LANCZOS)
            sheet.paste(thumb, (x0, y0))
            tag = "prev (-1)" if c_idx == 0 else ("cut (0)" if c_idx == 1 else "next (+1)")
            col = (167, 139, 250) if c_idx == 1 else (110, 110, 128)
            draw.rectangle([x0 - 1, y0 - 1, x0 + cw, y0 + ch], outline=col, width=1)
            draw.text((x0 + 4, y0 + ch + 12), f"f={n:04d} t={n/60.0:.3f}s [{tag}]", fill=(245, 245, 247), font=font)

    sheet_out = qa_dir / "final-cuts-check.png"
    sheet.save(sheet_out, format="PNG")
    print(f"[qa-sheet] saved -> {sheet_out}")


if __name__ == "__main__":
    main()
