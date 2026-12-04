#!/usr/bin/env python3
"""生成标识体系的全部图形。

记号的骨架取自 crates/mt-render/assets/fonts/latinmodern-math.otf 的积分号，笔画改成
等宽圆头；字标取自 Noto Sans Bold。两者都转成路径，产物不依赖查看者装了哪些字体。

    python3 docs/brand/build-assets.py

需要 fontTools、rsvg-convert 与 Pillow。改动几何参数后重跑，产物写进 assets/brand/。

    SVG 源：assets/brand/*.svg
    位图：  assets/brand/png/icon-{16,24,32,48,64,128,256}.png，assets/brand/icon.ico
    横幅：  assets/banner.svg（浅色）与 assets/banner-dark.svg（深色），1536 × 400
    社交：  assets/brand/social-preview.png，1280 × 640
    教程：  docs/tutorial/favicon.svg
"""

from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
SANS_FACE = Path("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf")
MATH_FACE = ROOT / "crates/mt-render/assets/fonts/latinmodern-math.otf"
OUT = ROOT / "assets/brand"
DOCS = ROOT / "docs/brand"

NAVY = "#032550"
PAPER = "#FBFAF7"
DARK = "#0B1220"
MUTED = "#5A6672"

# 积分号在 512 网格上的笔画与视觉外框，含外描边一半
STROKE_OUT, STROKE_IN = 62, 46
BOX = (175.0, 61.0, 333.0, 451.0)

METAL = (
    '<linearGradient id="metal" gradientUnits="userSpaceOnUse" x1="185" y1="70" x2="345" y2="440">'
    '<stop offset="0%" stop-color="#FFFFFF"/><stop offset="26%" stop-color="#E4EAED"/>'
    '<stop offset="58%" stop-color="#98A6AD"/><stop offset="82%" stop-color="#D6DEE2"/>'
    '<stop offset="100%" stop-color="#FFFFFF"/></linearGradient>'
)
METAL_DARK = (
    '<linearGradient id="metal" gradientUnits="userSpaceOnUse" x1="185" y1="70" x2="345" y2="440">'
    '<stop offset="0%" stop-color="#FFFFFF"/><stop offset="38%" stop-color="#F0F5F8"/>'
    '<stop offset="72%" stop-color="#C2D0D8"/><stop offset="100%" stop-color="#FFFFFF"/></linearGradient>'
)


def load(path):
    face = TTFont(path, fontNumber=0)
    return face, face.getGlyphSet(), face.getBestCmap(), face["head"].unitsPerEm


def draw(face_path, text, size, tracking):
    _, glyphs, cmap, upm = load(face_path)
    scale = size / upm
    x = 0.0
    parts = []
    for char in text:
        name = cmap[ord(char)]
        pen = SVGPathPen(glyphs)
        glyphs[name].draw(pen)
        commands = pen.getCommands()
        if commands:
            parts.append(
                f'<path transform="translate({x:.2f} 0) scale({scale:.5f} {-scale:.5f})" d="{commands}"/>'
            )
        x += glyphs[name].width * scale + tracking
    return "".join(parts), x


def integral(ink, silver, stroke_out=STROKE_OUT, stroke_in=STROKE_IN):
    # 笔画顺序：深色外圈先铺，金属内芯盖在上面
    path = (
        "M302 92 C264 92 254 128 254 168 L254 344 C254 384 244 420 206 420"
    )
    return (
        f'<path d="{path}" fill="none" stroke="{ink}" stroke-width="{stroke_out}" stroke-linecap="round"/>'
        f'<path d="{path}" fill="none" stroke="{silver}" stroke-width="{stroke_in}" stroke-linecap="round"/>'
    )


def mark(ink, metal_define, silver="url(#metal)"):
    """512 网格上的独立记号，记号居中。"""
    x0, y0, x1, y1 = BOX
    scale = 0.98
    x = 256 - (x0 + x1) / 2 * scale
    y = 256 - (y0 + y1) / 2 * scale
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512"'
        ' role="img" aria-label="mathtype-rs">\n'
        f'  <title>mathtype-rs</title>\n  <defs>{metal_define}</defs>\n'
        f'  <g transform="translate({x:.1f} {y:.1f}) scale({scale})">{integral(ink, silver)}</g>\n'
        "</svg>\n"
    )


def icon(metal_define, stroke_out, stroke_in, height=300):
    """方形应用图标：深蓝底，金属记号居中。"""
    x0, y0, x1, y1 = BOX
    scale = height / (y1 - y0)
    x = 256 - (x0 + x1) / 2 * scale
    y = 256 - (y0 + y1) / 2 * scale
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512"'
        ' role="img" aria-label="mathtype-rs 应用图标">\n'
        f'  <title>mathtype-rs</title>\n  <defs>{metal_define}</defs>\n'
        f'  <rect width="512" height="512" rx="112" fill="{NAVY}"/>\n'
        f'  <g transform="translate({x:.1f} {y:.1f}) scale({scale:.5f})">'
        f'{integral("#FFFFFF", "url(#metal)", stroke_out, stroke_in)}</g>\n'
        "</svg>\n"
    )


def lockup(word_ink, metal_define, ink=NAVY, silver="url(#metal)", height=140, size=64, gap=30, pad=8):
    """横排组合：记号加字标。"""
    glyphs, advance = draw(SANS_FACE, "mathtype-rs", 68, -1.0)
    x0, y0, x1, y1 = BOX
    scale = height / (y1 - y0)
    emblem_width = (x1 - x0) * scale
    width = pad + emblem_width + gap + advance * size / 68 + pad
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height + 2 * pad}"'
        f' width="{width:.0f}" height="{height + 2 * pad}" role="img" aria-label="mathtype-rs">\n'
        f'  <title>mathtype-rs</title>\n  <defs>{metal_define}</defs>\n'
        f'  <g transform="translate({pad - x0 * scale:.1f} {pad - y0 * scale:.1f}) scale({scale:.5f})">'
        f'{integral(ink, silver)}</g>\n'
        f'  <g transform="translate({pad + emblem_width + gap:.1f}'
        f' {pad + height / 2 + 17.7 * size / 68:.1f}) scale({size / 68:.5f})" fill="{word_ink}">'
        f'{glyphs}</g>\n'
        "</svg>\n"
    )


def equation(size=84):
    """在横幅右侧排 a² + b² = c²，返回图形与宽度。"""
    segments = [
        ("a", size, 0),
        ("2", size * 0.6, -size * 0.48),
        (" + b", size, 0),
        ("2", size * 0.6, -size * 0.48),
        (" = c", size, 0),
        ("2", size * 0.6, -size * 0.48),
    ]
    parts = []
    x = 0.0
    for text, segment_size, dy in segments:
        glyphs, advance = draw(MATH_FACE, text, segment_size, 0)
        parts.append(f'<g transform="translate({x:.1f} {dy:.1f})">{glyphs}</g>')
        x += advance
    return "".join(parts), x


def banner(dark=False):
    """README 与发布页头部横幅，1536 × 400，浅色与深色各一张。"""
    if dark:
        page, ink, metal, faint = DARK, "#E9EFF4", METAL_DARK, "#8FA0B0"
    else:
        page, ink, metal, faint = PAPER, NAVY, METAL, MUTED
    word_glyphs, _ = draw(SANS_FACE, "mathtype-rs", 68, -1.0)
    formula_glyphs, formula_width = equation()
    x0, y0, x1, y1 = BOX
    width, height = 1536, 400
    icon = 144
    icon_scale = icon / 512
    emblem = 300
    scale = emblem / (y1 - y0)
    ex = 256 - (x0 + x1) / 2 * scale
    ey = 256 - (y0 + y1) / 2 * scale
    word = 84 / 68
    formula_x = width - 56 - formula_width
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"'
        f' width="{width}" height="{height}" role="img" aria-label="mathtype-rs">\n'
        f'  <title>mathtype-rs</title>\n  <defs>{metal}</defs>\n'
        f'  <rect width="{width}" height="{height}" fill="{page}"/>\n'
        f'  <g transform="translate(104 128) scale({icon_scale:.5f})">\n'
        f'    <rect width="512" height="512" rx="112" fill="{NAVY}"/>\n'
        f'    <g transform="translate({ex:.1f} {ey:.1f}) scale({scale:.5f})">'
        f'{integral("#FFFFFF", "url(#metal)", 78, 60)}</g>\n'
        f'  </g>\n'
        f'  <g transform="translate(300 232) scale({word:.5f})" fill="{ink}">{word_glyphs}</g>\n'
        f'  <g transform="translate({formula_x:.1f} 242)" fill="{faint}">{formula_glyphs}</g>\n'
        "</svg>\n"
    )


def social_preview():
    """GitHub 社交预览，1280 × 640，只有记号与字标。"""
    glyphs, advance = draw(SANS_FACE, "mathtype-rs", 68, -1.0)
    x0, y0, x1, y1 = BOX
    height = 320
    scale = height / (y1 - y0)
    emblem_width = (x1 - x0) * scale
    word = 150 / 68
    gap = 70
    total = emblem_width + gap + advance * word
    left = (1280 - total) / 2
    top = (640 - height) / 2
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" width="1280" height="640">'
        f'  <defs>{METAL_DARK}</defs>\n'
        f'  <rect width="1280" height="640" fill="{NAVY}"/>\n'
        f'  <g transform="translate({left - x0 * scale:.1f} {top - y0 * scale:.1f}) scale({scale:.5f})">'
        f'{integral("#E9EFF4", "url(#metal)")}</g>\n'
        f'  <g transform="translate({left + emblem_width + gap:.1f}'
        f' {top + height / 2 + 17.7 * word:.1f}) scale({word:.5f})" fill="#FFFFFF">{glyphs}</g>\n'
        "</svg>\n"
    )


def favicon():
    """教程页 favicon，32 网格，纯白单描边。"""
    return icon(METAL_DARK, 120, 120, 330)


def overview():
    """一页看全：浅色、暗色、图标逐级缩小。"""
    light = lockup(NAVY, METAL)
    dark = lockup("#E9EFF4", METAL_DARK, ink="#E9EFF4")
    square = icon(METAL_DARK, 78, 60)
    square_small = icon(METAL_DARK, 120, 120, 330)
    import re

    def inner(svg):
        return re.search(r"</defs>(.*)</svg>", svg, re.S).group(1)

    def defs(svg, tag):
        block = re.search(r"<defs>(.*?)</defs>", svg, re.S).group(1)
        return block.replace('id="metal"', f'id="{tag}"')

    piece = inner(light).replace("url(#metal)", "url(#a)")
    piece_dark = inner(dark).replace("url(#metal)", "url(#b)")
    piece_icon = inner(square).replace("url(#metal)", "url(#c)")
    piece_icon_small = inner(square_small).replace("url(#metal)", "url(#d)")
    light_w = float(re.search(r'width="([\d.]+)"', light).group(1))
    light_h = float(re.search(r'height="([\d.]+)"', light).group(1))
    dark_w = float(re.search(r'width="([\d.]+)"', dark).group(1))
    dark_h = float(re.search(r'height="([\d.]+)"', dark).group(1))
    k = 620 / light_w
    kd = 110 / dark_h
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 720" width="1200" height="720">',
        f'<defs>{defs(light, "a")}{defs(dark, "b")}{defs(square, "c")}{defs(square_small, "d")}</defs>',
        f'<rect width="1200" height="720" fill="{PAPER}"/>',
        '<g font-family="Inter, Noto Sans SC, sans-serif" font-size="13" fill="#5A6672">',
        '<text x="64" y="44">浅色组合</text><text x="64" y="290">暗色组合</text>',
        '<text x="64" y="470">应用图标与逐级缩小</text></g>',
        f'<g transform="translate(64 68) scale({k:.4f})">{piece}</g>',
        f'<rect x="60" y="304" width="1080" height="140" rx="10" fill="{DARK}"/>',
        f'<g transform="translate(110 {304 + (140 - dark_h * kd) / 2:.1f}) scale({kd:.4f})">{piece_dark}</g>',
    ]
    for i, size in enumerate((160, 96, 48, 32, 16)):
        x = 64 + i * 190
        piece_icon_size = piece_icon_small if size <= 32 else piece_icon
        out.append(f'<g transform="translate({x} {488 + (160 - size)}) scale({size / 512:.5f})')
        out.append(f'">{piece_icon_size}</g>')
        out.append(f'<text x="{x}" y="690" font-family="Inter, Noto Sans SC, sans-serif" font-size="12"'
                   f' fill="#5A6672">{size} px</text>')
    out.append("</svg>\n")
    return "".join(out)


PNG_SIZES = (16, 24, 32, 48, 64, 128, 256)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)


def rasterize(svg_text, width, height):
    """rsvg-convert 渲染成 Pillow 位图。"""
    import io
    import subprocess

    from PIL import Image

    result = subprocess.run(
        ["rsvg-convert", "-w", str(width), "-h", str(height)],
        input=svg_text.encode("utf-8"),
        capture_output=True,
        check=True,
    )
    return Image.open(io.BytesIO(result.stdout)).convert("RGBA")


def main():
    from PIL import Image

    OUT.mkdir(parents=True, exist_ok=True)
    DOCS.mkdir(parents=True, exist_ok=True)
    (OUT / "png").mkdir(exist_ok=True)
    tutorial = ROOT / "docs/tutorial"

    svgs = {
        "mark.svg": mark(NAVY, METAL),
        "mark-dark.svg": mark("#E9EFF4", METAL_DARK),
        "icon.svg": icon(METAL_DARK, 78, 60, 300),
        "icon-small.svg": icon(METAL_DARK, 120, 120, 330),
        "lockup-light.svg": lockup(NAVY, METAL),
        "lockup-dark.svg": lockup("#E9EFF4", METAL_DARK, ink="#E9EFF4"),
    }
    for name, text in svgs.items():
        (OUT / name).write_text(text)
    (ROOT / "assets/banner.svg").write_text(banner())
    (ROOT / "assets/banner-dark.svg").write_text(banner(dark=True))
    (OUT / "social-preview.svg").write_text(social_preview())
    (DOCS / "overview.svg").write_text(overview())

    # 位图：32 及以下用单描边版，以上用勾边版
    icon_svg = svgs["icon.svg"]
    icon_small_svg = svgs["icon-small.svg"]
    frames = []
    for size in PNG_SIZES:
        source = icon_small_svg if size <= 32 else icon_svg
        image = rasterize(source, size, size)
        image.save(OUT / "png" / f"icon-{size}.png")
        frames.append(image)
    frames[-1].save(
        OUT / "icon.ico",
        format="ICO",
        sizes=[(size, size) for size in ICO_SIZES],
        append_images=frames[:-1],
    )
    rasterize(social_preview(), 1280, 640).save(OUT / "social-preview.png")
    (tutorial / "favicon.svg").write_text(favicon())
    print("assets written")


if __name__ == "__main__":
    main()
