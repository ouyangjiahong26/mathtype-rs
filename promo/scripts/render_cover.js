"use strict";

// 竖屏宣传封面渲染与安全区核验脚本：2 倍超采样渲染后再 Lanczos 缩回 1080x1920，消除旋转边缘锯齿。

const fs = require("fs");
const path = require("path");
const http = require("http");
const { spawnSync } = require("child_process");
const { chromium } = require("playwright-core");

const SCRIPTS_DIR = __dirname;
const PROMO_ROOT = path.resolve(SCRIPTS_DIR, "..");
const SYS_FONTS_DIR = process.env.SYS_FONTS_DIR || "/usr/share/fonts/opentype/noto";
const CHROME_PATH = process.env.CHROME_PATH || "/usr/bin/google-chrome";
const VENV_PYTHON = path.resolve(PROMO_ROOT, ".venv/bin/python");
const PYTHON_PATH = process.env.PYTHON_BIN || (fs.existsSync(VENV_PYTHON) ? VENV_PYTHON : "python3");
const PAGE_PATH = "/cover.html";

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".ttf": "font/ttf",
  ".ttc": "font/collection",
  ".otf": "font/otf",
  ".txt": "text/plain; charset=utf-8",
  ".tex": "text/plain; charset=utf-8"
};

function parseArgs(argv) {
  const o = {
    pagePath: PAGE_PATH,
    outJpg: path.resolve(PROMO_ROOT, "dist/brag.jpg"),
    alsoFinalJpg: "",
    previewDir: ""
  };
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--page" && argv[i + 1]) {
      const p = argv[++i];
      o.pagePath = p.startsWith("/") ? p : "/" + p;
    }
    else if (a === "--out" && argv[i + 1]) o.outJpg = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--also-out" && argv[i + 1]) o.alsoFinalJpg = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--preview-dir" && argv[i + 1]) o.previewDir = path.resolve(process.cwd(), argv[++i]);
  }
  return o;
}

function startServer() {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const p = decodeURIComponent(new URL(req.url, "http://127.0.0.1").pathname);
      const isSys = p.startsWith("/sysfonts/");
      const file = isSys
        ? path.resolve(SYS_FONTS_DIR, p.slice(10))
        : path.resolve(PROMO_ROOT, p.replace(/^\/+/, ""));
      const root = isSys ? SYS_FONTS_DIR : PROMO_ROOT;
      if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
        res.writeHead(404);
        res.end("Not Found: " + p);
        return;
      }
      res.writeHead(200, {
        "Content-Type": MIME[path.extname(file).toLowerCase()] || "application/octet-stream",
        "Cache-Control": "no-cache"
      });
      fs.createReadStream(file).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () =>
      resolve({ server, base: `http://127.0.0.1:${server.address().port}` })
    );
  });
}

async function auditLayout(page) {
  return page.evaluate(() => {
    const round1 = (v) => Math.round(v * 10) / 10;
    const targets = Array.isArray(window.COVER_AUDIT_SELECTORS)
      ? window.COVER_AUDIT_SELECTORS
      : [
          ".brand-pill",
          ".hook-row-1",
          ".hook-row-2",
          "#addin-card",
          "#hero-formula-card",
          "#footer-pills"
        ];
    const boxes = [];
    const violations = [];
    for (const sel of targets) {
      const el = document.querySelector(sel);
      if (!el) continue;
      const r = el.getBoundingClientRect();
      const b = {
        selector: sel,
        left: round1(r.left),
        top: round1(r.top),
        right: round1(r.right),
        bottom: round1(r.bottom),
        width: round1(r.width),
        height: round1(r.height)
      };
      boxes.push(b);
      if (b.top < 250 || b.bottom > 1536) {
        violations.push({ reason: "vertical-safezone", box: b });
      }
      if (b.bottom > 960 && b.right > 940) {
        violations.push({ reason: "lower-right-safezone", box: b });
      }
    }
    return { boxes, violations };
  });
}

function downsampleAndSave(hiResPngPath, outJpgPaths, previewSheetPath, safePngPath) {
  const pyCode = `
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

hi_png = Path(sys.argv[1])
out_jpgs = [Path(p) for p in sys.argv[2].split("|") if p]
sheet_out = Path(sys.argv[3]) if sys.argv[3] else None
safe_hi_png = Path(sys.argv[4]) if sys.argv[4] else None
font_path = Path(${JSON.stringify(path.resolve(PROMO_ROOT, "assets/fonts/JetBrainsMono-Variable.ttf"))})

im_hi = Image.open(hi_png).convert("RGB")
im = im_hi.resize((1080, 1920), Image.Resampling.LANCZOS)

for dst in out_jpgs:
    dst.parent.mkdir(parents=True, exist_ok=True)
    im.save(dst, format="JPEG", quality=96, subsampling=0, optimize=True)
    print(f"[cover] saved 1080x1920 JPEG -> {dst} ({dst.stat().st_size} bytes)")

if sheet_out:
    sheet_out.parent.mkdir(parents=True, exist_ok=True)
    font = ImageFont.truetype(str(font_path), 18)
    # 拼合：1) 完整 9:16 缩略  2) 安全区叠加  3) 3:4 中心裁切  4) 手机信息流极小缩略图 (180x320)
    sheet = Image.new("RGB", (1520, 1060), (14, 14, 22))
    draw = ImageDraw.Draw(sheet)

    p_full = im.resize((540, 960), Image.Resampling.LANCZOS)
    sheet.paste(p_full, (28, 28))
    draw.rectangle([27, 27, 568, 988], outline=(167, 139, 250), width=1)
    draw.text((28, 1002), "9:16 Full Cover (1080x1920)", fill=(240, 240, 245), font=font)

    if safe_hi_png and safe_hi_png.is_file():
        im_safe = Image.open(safe_hi_png).convert("RGB").resize((360, 640), Image.Resampling.LANCZOS)
        sheet.paste(im_safe, (604, 28))
        draw.rectangle([603, 27, 964, 668], outline=(110, 110, 130), width=1)
        draw.text((604, 680), "Safe-Zone Check", fill=(210, 210, 220), font=font)

    crop_34 = im.crop((0, 240, 1080, 1680)).resize((480, 640), Image.Resampling.LANCZOS)
    sheet.paste(crop_34, (1004, 28))
    draw.rectangle([1003, 27, 1484, 668], outline=(167, 139, 250), width=1)
    draw.text((1004, 680), "3:4 Feed Center Crop (1080x1440)", fill=(240, 240, 245), font=font)

    tiny = im.resize((162, 288), Image.Resampling.LANCZOS)
    sheet.paste(tiny, (604, 732))
    draw.rectangle([603, 731, 766, 1020], outline=(167, 139, 250), width=1)
    draw.text((790, 850), "Mobile Feed Squint Test\\n(162x288 thumbnail)", fill=(210, 210, 220), font=font)

    sheet.save(sheet_out, format="PNG")
    print(f"[preview-sheet] saved -> {sheet_out}")
`;
  const outs = [outJpgPaths.filter(Boolean).join("|")];
  const res = spawnSync(
    PYTHON_PATH,
    ["-c", pyCode, hiResPngPath, outs[0], previewSheetPath || "", safePngPath || ""],
    { stdio: "inherit" }
  );
  if (res.status !== 0) {
    throw new Error(`Python image processing exited with status ${res.status}`);
  }
}

async function main() {
  const opts = parseArgs(process.argv);
  const { server, base } = await startServer();
  let browser;
  try {
    browser = await chromium.launch({
      executablePath: CHROME_PATH,
      headless: true,
      args: [
        "--disable-gpu",
        "--disable-dev-shm-usage",
        "--font-render-hinting=none",
        "--force-color-profile=srgb",
        "--hide-scrollbars"
      ]
    });
    const context = await browser.newContext({
      viewport: { width: 1080, height: 1920 },
      deviceScaleFactor: 2
    });
    const page = await context.newPage();
    page.on("pageerror", (e) => console.error("[pageerror]", e));
    page.on("console", (m) => {
      if (m.type() === "error") console.error("[console]", m.text());
    });

    await page.goto(base + opts.pagePath, { waitUntil: "networkidle" });
    await page.evaluate(() => window.waitCoverReady());

    const audit = await auditLayout(page);
    console.log(JSON.stringify(audit, null, 2));
    if (audit.violations.length > 0) {
      console.error("[audit] layout violated safe zone!");
      process.exitCode = 1;
    }

    const workDir = opts.previewDir || path.dirname(opts.outJpg);
    fs.mkdirSync(workDir, { recursive: true });
    const tmpHiPng = path.join(workDir, "_cover_2x_tmp.png");
    const tmpSafePng = opts.previewDir ? path.join(workDir, "_cover_safe_2x_tmp.png") : "";
    const sheetPath = opts.previewDir ? path.join(opts.previewDir, "cover-qa-sheet.png") : "";

    await page.evaluate(() => window.setSafeZone(false));
    await page.screenshot({ path: tmpHiPng, type: "png" });

    if (tmpSafePng) {
      await page.evaluate(() => window.setSafeZone(true));
      await page.screenshot({ path: tmpSafePng, type: "png" });
    }

    downsampleAndSave(tmpHiPng, [opts.outJpg, opts.alsoFinalJpg], sheetPath, tmpSafePng);

    fs.rmSync(tmpHiPng, { force: true });
    if (tmpSafePng) fs.rmSync(tmpSafePng, { force: true });
  } finally {
    if (browser) await browser.close();
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
