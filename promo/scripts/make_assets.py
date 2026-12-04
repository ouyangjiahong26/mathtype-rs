"""生成宣传片所需的矢量素材：竖屏的修改前后公式 (3.1)、横屏的欧拉恒等式，以及加载项“编辑与转换”组按钮。

四条公式都由仓库的 mathtype-rs 实际排版。竖屏在 f(x) 里补上参数 μ、σ，横屏把 e^{iπ} = −1 写成
e^{iπ} + 1 = 0。减号统一用真减号 U+2212，二元减号使用 \\mathbin 以获得与加号一致的间距。
"""

import subprocess
import sys
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
PROMO_ROOT = SCRIPTS_DIR.parent
REPO_ROOT = PROMO_ROOT.parent
BIN = REPO_ROOT / "target/release/mathtype-rs"
FORMULAS_OUT = PROMO_ROOT / "assets/formulas"
EULER_OUT = PROMO_ROOT / "assets/formulas-euler"
UI_OUT = PROMO_ROOT / "assets/ui"

FORMULAS = {
    "eq31-before": r"f(x) = \frac{1}{\sqrt{2\pi\sigma^2}} \exp\left(-\frac{(x\mathbin{-}\mu)^2}{2\sigma^2}\right)",
    "eq31-after": r"f(x;\mu,\sigma) = \frac{1}{\sqrt{2\pi\sigma^2}} \exp\left(-\frac{(x\mathbin{-}\mu)^2}{2\sigma^2}\right)",
}

# 横屏用的欧拉恒等式，与竖屏那套分开落盘，两版互不影响。
EULER_FORMULAS = {
    "eq31-before": r"e^{i\pi} = -1",
    "eq31-after": r"e^{i\pi} + 1 = 0",
}


def emit_formulas(formulas, out_dir):
    out_dir.mkdir(parents=True, exist_ok=True)
    for name, tex in formulas.items():
        src = true_minus(tex)
        (out_dir / f"{name}.tex").write_text(src + "\n", encoding="utf-8")
        subprocess.run(
            [str(BIN), src, "--from", "latex", "--to", "svg", "--size", "24", "--out", str(out_dir / f"{name}.svg")],
            check=True,
        )


def true_minus(tex):
    return tex.replace("-", "\u2212")


# “编辑与转换”组的前四个按钮，标签与顺序按 apps/wps-addin/ribbon.xml。编辑公式与复制公式的图标
# 照 apps/wps-addin/images/edit_equation.png、copy_equation.png 重绘，其余两个复用 draw_icons.py。
sys.path.insert(0, str(SCRIPTS_DIR))
from draw_icons import ACCENT, FONT, INK, MUTED, ICONS, icon_group  # noqa: E402

ICONS["edit_equation"] = (
    f'<path d="M7 25 L23 9" stroke="{INK}" stroke-width="5.2" stroke-linecap="butt"/>'
    f'<path d="M23 9 L26.5 5.5" stroke="{ACCENT}" stroke-width="5.2" stroke-linecap="round"/>'
    f'<path d="M4.5 27.5 L7 25" stroke="{ACCENT}" stroke-width="5.2" stroke-linecap="round"/>'
)
ICONS["copy_equation"] = (
    f'<rect x="4" y="4" width="15" height="15" rx="1.5" fill="none" stroke="{MUTED}" stroke-width="2.4"/>'
    f'<rect x="11" y="11" width="16" height="16" rx="1.5" fill="none" stroke="{INK}" stroke-width="2.6"/>'
)

EDIT_GROUP = ("编辑与转换", [("edit_equation", "编辑公式"), ("copy_equation", "复制公式"),
                         ("to_equation", "转为公式"), ("to_latex", "转为 LaTeX")])


def edit_group():
    """“编辑与转换”组的大按钮版，尺寸与 draw_icons.hero_group 一致，供竖屏画面使用。"""
    title, buttons = EDIT_GROUP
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
    UI_OUT.mkdir(parents=True, exist_ok=True)
    (UI_OUT / "ribbon-edit-group.svg").write_text(edit_group(), encoding="utf-8")
    emit_formulas(FORMULAS, FORMULAS_OUT)
    emit_formulas(EULER_FORMULAS, EULER_OUT)
    print("done")
