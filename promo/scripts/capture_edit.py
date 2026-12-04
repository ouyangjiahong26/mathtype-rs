"""在私有 Xvfb 会话里驱动真实 mathtype-rs 编辑器，截取宣传片用的逐键编辑态。

复用 scripts/xvfb_editor.py 的 Session、canvas_box 与 whiteness。
把欧拉恒等式 e^{iπ} = −1 用退格加键入改写成 e^{iπ} + 1 = 0，输出 5 个编辑态到 assets/editor/。
两版宣传片共用这批截图。画布用 800% 缩放：欧拉恒等式只有一行，400% 下只占画布左侧一小块。
"""

import json
import shutil
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from PIL import Image

SCRIPTS_DIR = Path(__file__).resolve().parent
PROMO_ROOT = SCRIPTS_DIR.parent
sys.path.insert(0, str(SCRIPTS_DIR))

from xvfb_editor import Session, canvas_box, whiteness  # noqa: E402

SRC_TEX = PROMO_ROOT / "assets/formulas/eq31-before.tex"
OUT_DIR = PROMO_ROOT / "assets/editor"


def measure_canvas_elements(off_im: Image.Image, on_im: Image.Image, box: tuple[int, int, int, int]):
    """在 canvas_box 内测出公式墨迹包围盒与闪烁光标包围盒（均为窗口坐标 [x, y, w, h]）。"""
    x0, y0, x1, y1 = box
    off_g = np.asarray(off_im.crop(box).convert("L"), dtype=np.int16)
    on_g = np.asarray(on_im.crop(box).convert("L"), dtype=np.int16)

    ink_ys, ink_xs = np.nonzero(off_g < 240)
    if len(ink_xs) == 0:
        ink_bbox = [x0, y0, 0, 0]
    else:
        ix0, ix1 = int(ink_xs.min()), int(ink_xs.max())
        iy0, iy1 = int(ink_ys.min()), int(ink_ys.max())
        ink_bbox = [x0 + ix0, y0 + iy0, ix1 - ix0 + 1, iy1 - iy0 + 1]

    diff = np.abs(off_g - on_g)
    cy, cx = np.nonzero(diff > 40)
    if len(cx) == 0:
        caret_bbox = None
    else:
        cx0, cx1 = int(cx.min()), int(cx.max())
        cy0, cy1 = int(cy.min()), int(cy.max())
        caret_bbox = [x0 + cx0, y0 + cy0, cx1 - cx0 + 1, cy1 - cy0 + 1]

    return ink_bbox, caret_bbox


def capture_state(session: Session, idx: int, label: str, box: tuple[int, int, int, int]):
    time.sleep(0.35)
    frames = session.settle_grab(10)
    on_im = min(frames, key=lambda f: whiteness(f, box))
    off_im = max(frames, key=lambda f: whiteness(f, box))

    off_name = f"edit-{idx:02d}-window.png"
    on_name = f"edit-{idx:02d}-window-caret.png"
    off_im.save(OUT_DIR / off_name)
    on_im.save(OUT_DIR / on_name)

    ink_bbox, caret_bbox = measure_canvas_elements(off_im, on_im, box)
    print(f"[edit-{idx:02d}] {label}: ink={ink_bbox}, caret={caret_bbox}")
    return {
        "index": idx,
        "label": label,
        "window_file": off_name,
        "caret_file": on_name,
        "ink_bbox": ink_bbox,
        "caret_bbox": caret_bbox,
    }


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp_tex = Path(tmpdir) / "eq31-edit.tex"
        shutil.copyfile(SRC_TEX, tmp_tex)

        session = Session(tmp_tex, size=(1800, 1120))
        states = []
        try:
            # 切到 800% 缩放，把光标移到公式末尾。
            session.key("8", ("Control_L",))
            time.sleep(0.35)
            session.key("End")
            time.sleep(0.15)

            # 画布在整段操作里不动，先量一次。
            box = canvas_box(session.settle_grab(1)[0])
            print(f"[canvas] {box}")

            st1 = capture_state(session, 1, "e^{iπ} = −1", box)
            states.append(st1)

            # 退格三次删掉「= −1」，再键入「+ 1 = 0」。
            for _ in range(3):
                session.key("BackSpace")
                time.sleep(0.10)
            states.append(capture_state(session, 2, "e^{iπ}", box))

            session.key("plus")
            states.append(capture_state(session, 3, "e^{iπ} +", box))

            session.key("1")
            states.append(capture_state(session, 4, "e^{iπ} + 1", box))

            session.key("equal")
            time.sleep(0.10)
            session.key("0")
            states.append(capture_state(session, 5, "e^{iπ} + 1 = 0", box))

            # Ctrl+S 回写副本，核对真实编辑后的 LaTeX 内容。
            session.key("s", ("Control_L",))
            time.sleep(0.35)
        finally:
            session.close()

        saved_tex = tmp_tex.read_text(encoding="utf-8").strip()
        print(f"[saved tex] {saved_tex}")

    meta = {
        "window_size": [1800, 1120],
        "canvas_box": list(box),
        "saved_tex": saved_tex,
        "states": states,
    }
    meta_path = OUT_DIR / "edit-meta.json"
    meta_path.write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[edit-meta] wrote {meta_path}")


if __name__ == "__main__":
    main()
