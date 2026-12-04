"""Drive the real mathtype-rs editor inside a private Xvfb server and capture it.

Xvfb runs on its own display, so key events sent with XTEST reach the editor without touching
the user's desktop. The editor renders at a 2x scale factor for crisp, HiDPI-sized captures.

Usage:
  xvfb_editor.py still   <tex> <out.png> [keys...]     one frame after the given key presses
  xvfb_editor.py typing  <out_dir>                      type the normal distribution keystroke by keystroke
"""

import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image
from Xlib import X, XK, display
from Xlib.ext import xtest

PROMO_ROOT = Path(__file__).resolve().parents[1]
REPO_ROOT = PROMO_ROOT.parent
BIN = REPO_ROOT / "target/release/mathtype-rs"
_LOCAL_XVFB = PROMO_ROOT / ".tools/xvfb/usr/bin/Xvfb"
XVFB = os.environ.get("XVFB_BIN") or (str(_LOCAL_XVFB) if _LOCAL_XVFB.exists() else (shutil.which("Xvfb") or "Xvfb"))
DISP = ":99"
SCALE = "2"


class Session:
    def __init__(self, tex, size=(1800, 1120)):
        self.xvfb = subprocess.Popen(
            [str(XVFB), DISP, "-screen", "0", f"{size[0]}x{size[1]}x24", "-nolisten", "tcp", "-dpi", "192"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        time.sleep(0.8)
        env = dict(os.environ, DISPLAY=DISP, WAYLAND_DISPLAY="", WINIT_X11_SCALE_FACTOR=SCALE,
                   LIBGL_ALWAYS_SOFTWARE="1")
        self.app = subprocess.Popen([str(BIN), "--edit", str(tex)], env=env,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        self.d = display.Display(DISP)
        self.win = None
        for _ in range(80):
            time.sleep(0.1)
            self.win = self._find()
            if self.win:
                break
        if not self.win:
            err = self.app.stderr.read().decode() if self.app.poll() is not None else ""
            self.close()
            raise RuntimeError(f"editor window not found {err}")
        time.sleep(1.5)
        self.win.set_input_focus(X.RevertToPointerRoot, X.CurrentTime)
        self.d.sync()
        time.sleep(0.2)

    def _find(self):
        stack = [self.d.screen().root]
        best = None
        while stack:
            w = stack.pop()
            try:
                cls = w.get_wm_class() or ()
                if any("mathtype" in c.lower() for c in cls):
                    g = w.get_geometry()
                    if g.width > 200 and (best is None or g.width * g.height > best[1]):
                        best = (w, g.width * g.height)
                stack.extend(w.query_tree().children)
            except Exception:
                pass
        return best[0] if best else None

    def key(self, keysym, mods=()):
        d = self.d
        mod_codes = [d.keysym_to_keycode(XK.string_to_keysym(m)) for m in mods]
        sym = XK.string_to_keysym(keysym)
        code = d.keysym_to_keycode(sym)
        shift = False
        if code == 0:
            raise ValueError(f"no keycode for {keysym}")
        # Characters that need Shift on a US layout.
        if d.keycode_to_keysym(code, 0) != sym and d.keycode_to_keysym(code, 1) == sym:
            shift = True
        if shift:
            mod_codes = mod_codes + [d.keysym_to_keycode(XK.string_to_keysym("Shift_L"))]
        for c in mod_codes:
            xtest.fake_input(d, X.KeyPress, c)
        xtest.fake_input(d, X.KeyPress, code)
        xtest.fake_input(d, X.KeyRelease, code)
        for c in reversed(mod_codes):
            xtest.fake_input(d, X.KeyRelease, c)
        d.sync()

    def grab(self):
        g = self.win.get_geometry()
        raw = self.win.get_image(0, 0, g.width, g.height, X.ZPixmap, 0xFFFFFFFF)
        return Image.frombytes("RGB", (g.width, g.height), raw.data, "raw", "BGRX")

    def settle_grab(self, tries=8):
        """Grab several frames across a caret blink and keep the caret-off one if wanted."""
        frames = []
        for _ in range(tries):
            frames.append(self.grab())
            time.sleep(0.12)
        return frames

    def close(self):
        for p in (getattr(self, "app", None), self.xvfb):
            if p and p.poll() is None:
                p.kill()
                p.wait()


def canvas_box(im):
    """The white canvas: the largest run of near-white rows in the lower half."""
    w, h = im.size
    g = im.convert("L")
    rows = []
    for y in range(h // 3, h):
        line = g.crop((w // 4, y, w * 3 // 4, y + 1))
        rows.append((y, sum(line.getdata()) / (w // 2)))
    white = [y for y, v in rows if v > 245]
    if not white:
        return (0, 0, w, h)
    top, bottom = white[0], white[-1]
    # Horizontal bounds on the middle row of the canvas.
    mid = (top + bottom) // 2
    xs = [x for x in range(w) if g.getpixel((x, mid)) > 245]
    return (xs[0], top, xs[-1] + 1, bottom + 1)


TYPING_STATES = [
    r"f",
    r"f(x)",
    r"f(x)=",
    r"f(x)=\frac{1}{}",
    r"f(x)=\frac{1}{\sqrt{}}",
    r"f(x)=\frac{1}{\sqrt{2\pi\sigma^2}}",
    r"f(x)=\frac{1}{\sqrt{2\pi\sigma^2}}\exp\left(\right)",
    r"f(x)=\frac{1}{\sqrt{2\pi\sigma^2}}\exp\left(\u2212\frac{}{}\right)",
    r"f(x)=\frac{1}{\sqrt{2\pi\sigma^2}}\exp\left(\u2212\frac{(x\mathbin{\u2212}\mu)^2}{}\right)",
    r"f(x)=\frac{1}{\sqrt{2\pi\sigma^2}}\exp\left(\u2212\frac{(x\mathbin{\u2212}\mu)^2}{2\sigma^2}\right)",
]


def whiteness(im, box):
    return sum(1 for p in im.crop(box).convert("L").getdata() if p > 250)


def typing(out_dir):
    out_dir.mkdir(parents=True, exist_ok=True)
    work = out_dir / "src"
    work.mkdir(exist_ok=True)
    for i, state in enumerate(TYPING_STATES, 1):
        tex = work / f"type-{i:02d}.tex"
        tex.write_text(state.replace(r"\u2212", "\u2212") + "\n", encoding="utf-8")
        s = Session(tex)
        try:
            s.key("4", ("Control_L",))
            time.sleep(0.3)
            s.key("End")
            time.sleep(0.8)
            frames = s.settle_grab(10)
        finally:
            s.close()
        box = canvas_box(frames[0])
        on = min(frames, key=lambda f: whiteness(f, box))
        off = max(frames, key=lambda f: whiteness(f, box))
        off.save(out_dir / f"type-{i:02d}-window.png")
        off.crop(box).save(out_dir / f"type-{i:02d}-canvas.png")
        on.crop(box).save(out_dir / f"type-{i:02d}-canvas-caret.png")
        print(i, state, box)


if __name__ == "__main__":
    mode = sys.argv[1]
    if mode == "typing":
        typing(Path(sys.argv[2]))
    elif mode == "still":
        tex, out = Path(sys.argv[2]), Path(sys.argv[3])
        keys = sys.argv[4:]
        s = Session(tex)
        try:
            for k in keys:
                if "+" in k:
                    *mods, last = k.split("+")
                    s.key(last, tuple(mods))
                else:
                    s.key(k)
                time.sleep(0.15)
            time.sleep(0.8)
            frames = s.settle_grab()
            frames[0].save(out)
            print(out, frames[0].size, "canvas", canvas_box(frames[0]))
        finally:
            s.close()
