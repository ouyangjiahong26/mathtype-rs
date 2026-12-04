"""Vector redraws of the WPS add-in icons and a ribbon built from ribbon.xml's real labels.

The 32x32 PNG icons in apps/wps-addin/images blur when enlarged; these SVGs keep their shapes
and two-tone scheme (ink plus one accent) so they stay sharp at any size. Colours are CSS
variables, so the video can recolour the accent without editing the files.
"""

from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "assets/ui"

INK = "var(--icon-ink, #2B2F36)"
ACCENT = "var(--icon-accent, #2F6DB5)"
MUTED = "var(--icon-muted, #9AA3AD)"

RADICAL = "M{x0} {y0} L{x1} {y1} L{x2} {y2} L{x3} {y3} L{x4} {y3}"


def radical(x, y, s):
    """A square-root sign whose bar starts at (x, y), scaled by s."""
    pts = dict(
        x0=x - 11 * s, y0=y + 10 * s,
        x1=x - 8 * s, y1=y + 8 * s,
        x2=x - 4.5 * s, y2=y + 17 * s,
        x3=x, y3=y,
        x4=x + 14 * s,
    )
    return f'<path d="{RADICAL.format(**pts)}" fill="none" stroke="{INK}" stroke-width="{2.6 * s:.2f}" stroke-linecap="round" stroke-linejoin="round"/>'


def svg(body, size=32):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}">'
        f"{body}</svg>\n"
    )


ICONS = {
    "insert_inline": (
        f'<line x1="3" y1="5" x2="29" y2="5" stroke="{MUTED}" stroke-width="2" stroke-linecap="round"/>'
        + radical(14, 10, 0.75)
        + f'<line x1="3" y1="27" x2="29" y2="27" stroke="{MUTED}" stroke-width="2" stroke-linecap="round"/>'
    ),
    "insert_display": radical(13, 6, 0.95)
    + f'<line x1="3" y1="28" x2="29" y2="28" stroke="{MUTED}" stroke-width="2" stroke-linecap="round"/>',
    "insert_numbered_right": radical(11, 9, 0.7)
    + f'<path d="M24 12 L27 10 L27 24" fill="none" stroke="{ACCENT}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>',
    "insert_numbered_left": f'<path d="M4 12 L7 10 L7 24" fill="none" stroke="{ACCENT}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>'
    + radical(20, 9, 0.7),
    "cross_reference": f'<circle cx="12" cy="16" r="7" fill="none" stroke="{INK}" stroke-width="2.8"/>'
    f'<circle cx="20" cy="16" r="7" fill="none" stroke="{ACCENT}" stroke-width="2.8"/>',
    "toggle": f'<path d="M3 10 H24" stroke="{INK}" stroke-width="2.8" stroke-linecap="round"/>'
    f'<path d="M20 5 L27 10 L20 15 Z" fill="{INK}"/>'
    f'<path d="M29 22 H8" stroke="{ACCENT}" stroke-width="2.8" stroke-linecap="round"/>'
    f'<path d="M12 17 L5 22 L12 27 Z" fill="{ACCENT}"/>',
    "format_equations": "".join(
        f'<line x1="4" y1="{y}" x2="28" y2="{y}" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>'
        f'<rect x="{x - 3}" y="{y - 4}" width="6" height="8" rx="1.2" fill="{ACCENT}"/>'
        for x, y in [(19, 8), (11, 16), (17, 24)]
    ),
    "batch_convert": f'<rect x="4" y="4" width="18" height="13" rx="1.5" fill="none" stroke="{MUTED}" stroke-width="2.2"/>'
    f'<rect x="7" y="8" width="18" height="13" rx="1.5" fill="#FFFFFF" stroke="{MUTED}" stroke-width="2.2"/>'
    f'<rect x="10" y="13" width="18" height="13" rx="1.5" fill="#FFFFFF" stroke="{INK}" stroke-width="2.4"/>',
    "numbering_settings": "".join(
        f'<rect x="15" y="2" width="2" height="5" rx="1" fill="{INK}" transform="rotate({a} 16 16)"/>'
        for a in range(0, 360, 45)
    )
    + f'<circle cx="16" cy="16" r="9" fill="#FFFFFF" stroke="{INK}" stroke-width="2.4"/>'
    f'<path d="M14 12.5 L16.5 11 L16.5 21" fill="none" stroke="{ACCENT}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
    "to_equation": radical(15, 7, 0.85)
    + f'<path d="M17 15 L25 26 M25 15 L17 26" stroke="{ACCENT}" stroke-width="2.8" stroke-linecap="round"/>',
    "to_latex": f'<text x="16" y="21" text-anchor="middle" font-family="Latin Modern Roman, CMU Serif, Times New Roman, serif" font-size="13" font-weight="700" fill="{INK}">T<tspan dy="2.5">E</tspan><tspan dy="-2.5">X</tspan></text>',
}

# Groups and labels exactly as apps/wps-addin/ribbon.xml defines them.
GROUPS = [
    ("插入公式", [("insert_inline", "内联公式"), ("insert_display", "行间公式"),
                ("insert_numbered_right", "右编号公式"), ("insert_numbered_left", "左编号公式")]),
    ("编号", [("cross_reference", "交叉引用"), ("numbering_settings", "公式编号设置")]),
    ("编辑与转换", [("to_equation", "转为公式"), ("to_latex", "转为 LaTeX"), ("toggle", "智能切换")]),
    ("文档", [("format_equations", "重设公式首选项…"), ("batch_convert", "批量转换…")]),
]

FONT = "Noto Sans CJK SC, Microsoft YaHei, sans-serif"


def icon_group(name, x, y, size):
    s = size / 32
    return f'<g id="btn-{name}" transform="translate({x} {y}) scale({s:.4f})">{ICONS[name]}</g>'


def ribbon():
    """Full add-in tab: one row of large buttons with group captions underneath."""
    btn_w, gap, pad = 112, 0, 18
    x = pad
    parts = []
    for gi, (title, buttons) in enumerate(GROUPS):
        gx = x
        for name, label in buttons:
            btn_w = max(112, 15 * len(label) + 28)
            parts.append(f'<g class="ribbon-button" data-id="{name}">')
            parts.append(f'<rect class="hit" x="{x + 4}" y="58" width="{btn_w - 8}" height="104" rx="8" fill="transparent"/>')
            parts.append(icon_group(name, x + btn_w / 2 - 22, 70, 44))
            parts.append(
                f'<text x="{x + btn_w / 2}" y="140" text-anchor="middle" font-family="{FONT}" '
                f'font-size="15" fill="#2B2F36">{label}</text>'
            )
            parts.append("</g>")
            x += btn_w + gap
        parts.append(
            f'<text x="{(gx + x) / 2}" y="186" text-anchor="middle" font-family="{FONT}" '
            f'font-size="13" fill="#7A828C">{title}</text>'
        )
        if gi < len(GROUPS) - 1:
            parts.append(f'<line x1="{x + 6}" y1="64" x2="{x + 6}" y2="192" stroke="#D9DDE2" stroke-width="1"/>')
            x += 12
    width = x + pad
    tab = (
        f'<rect x="0" y="0" width="{width}" height="44" fill="#F3F4F6"/>'
        f'<rect x="{pad}" y="8" width="132" height="36" rx="6" fill="#FFFFFF"/>'
        f'<text x="{pad + 66}" y="32" text-anchor="middle" font-family="{FONT}" font-size="16" '
        f'font-weight="600" fill="#2F6DB5">MathType-rs</text>'
        f'<rect x="{pad + 34}" y="40" width="64" height="3" rx="1.5" fill="#2F6DB5"/>'
    )
    body = (
        f'<rect x="0" y="0" width="{width}" height="206" rx="12" fill="#FFFFFF"/>' + tab + "".join(parts)
    )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 206" width="{width}" height="206">'
        f"{body}</svg>\n"
    )


def hero_group():
    """The 插入公式 group alone, sized for a vertical frame."""
    title, buttons = GROUPS[0]
    btn_w = 200
    width = btn_w * len(buttons) + 40
    parts = []
    for i, (name, label) in enumerate(buttons):
        x = 20 + i * btn_w
        parts.append(f'<g class="ribbon-button" data-id="{name}">')
        parts.append(f'<rect class="hit" x="{x + 10}" y="20" width="{btn_w - 20}" height="190" rx="18" fill="transparent"/>')
        parts.append(icon_group(name, x + btn_w / 2 - 44, 40, 88))
        parts.append(
            f'<text x="{x + btn_w / 2}" y="180" text-anchor="middle" font-family="{FONT}" '
            f'font-size="28" fill="#2B2F36">{label}</text>'
        )
        parts.append("</g>")
    parts.append(
        f'<text x="{width / 2}" y="246" text-anchor="middle" font-family="{FONT}" font-size="22" fill="#7A828C">{title}</text>'
    )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 270" width="{width}" height="270">'
        f'<rect x="0" y="0" width="{width}" height="270" rx="24" fill="#FFFFFF"/>{"".join(parts)}</svg>\n'
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, body in ICONS.items():
        (OUT / f"{name}.svg").write_text(svg(body), encoding="utf-8")
    (OUT / "ribbon-full.svg").write_text(ribbon(), encoding="utf-8")
    (OUT / "ribbon-insert-group.svg").write_text(hero_group(), encoding="utf-8")
    print("written", len(ICONS), "icons")
