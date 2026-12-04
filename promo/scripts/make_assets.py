"""生成宣传片所需的矢量素材：欧拉恒等式修改前后的两条公式。

两条公式都由仓库的 mathtype-rs 实际排版，修改后把 e^{iπ} = −1 写成 e^{iπ} + 1 = 0。
减号统一用真减号 U+2212。
"""

import subprocess
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
PROMO_ROOT = SCRIPTS_DIR.parent
REPO_ROOT = PROMO_ROOT.parent
BIN = REPO_ROOT / "target/release/mathtype-rs"
FORMULAS_OUT = PROMO_ROOT / "assets/formulas"

FORMULAS = {
    "eq31-before": r"e^{i\pi} = -1",
    "eq31-after": r"e^{i\pi} + 1 = 0",
}


def true_minus(tex):
    return tex.replace("-", "\u2212")


if __name__ == "__main__":
    FORMULAS_OUT.mkdir(parents=True, exist_ok=True)
    for name, tex in FORMULAS.items():
        src = true_minus(tex)
        (FORMULAS_OUT / f"{name}.tex").write_text(src + "\n", encoding="utf-8")
        subprocess.run(
            [str(BIN), src, "--from", "latex", "--to", "svg", "--size", "24", "--out", str(FORMULAS_OUT / f"{name}.svg")],
            check=True,
        )
    print("done")
