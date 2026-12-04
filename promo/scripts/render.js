"use strict";

// 宣传片渲染脚本：支持 stills、qa、draft（30 fps）、final（180 fps 子帧混合输出 60 fps）。
// 静态服务以 promo/ 为根，系统中文字体经 /sysfonts/ 提供，Chrome 默认使用本机 /usr/bin/google-chrome。

const fs = require("fs");
const os = require("os");
const path = require("path");
const http = require("http");
const { spawn } = require("child_process");
const { chromium } = require("playwright-core");

const SCRIPTS_DIR = __dirname;
const PROMO_ROOT = path.resolve(SCRIPTS_DIR, "..");
const REPO_ROOT = path.resolve(PROMO_ROOT, "..");
const BRAND_DIR = path.resolve(REPO_ROOT, "assets/brand");
const SYS_FONTS_DIR = process.env.SYS_FONTS_DIR || "/usr/share/fonts/opentype/noto";
const CHROME_PATH = process.env.CHROME_PATH || "/usr/bin/google-chrome";
const BUNDLED_FFMPEG = path.resolve(
  PROMO_ROOT,
  ".venv/lib/python3.12/site-packages/imageio_ffmpeg/binaries/ffmpeg-linux-x86_64-v9.0.2"
);
const FFMPEG_PATH = process.env.FFMPEG_BIN || (fs.existsSync(BUNDLED_FFMPEG) ? BUNDLED_FFMPEG : "ffmpeg");
const DEFAULT_AUDIO_PATH = path.resolve(PROMO_ROOT, "assets/audio/mix-master.wav");
const DEFAULT_PAGE_PATH = "/index.html";

const MIME = {
  ".html": "text/html; charset=utf-8", ".js": "application/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png",
  ".jpg": "image/jpeg", ".ttf": "font/ttf", ".ttc": "font/collection", ".otf": "font/otf",
  ".txt": "text/plain; charset=utf-8", ".tex": "text/plain; charset=utf-8"
};

function parseArgs(argv) {
  const o = {
    mode: "stills",
    pagePath: DEFAULT_PAGE_PATH,
    width: 1080,
    height: 1920,
    qaPreset: "vertical",
    cuts: [0, 3.5, 4.0, 7.0, 9.0, 11.0, 14.0, 16.0, 18.0, 20.0],
    times: [1.6, 4.6, 11.2],
    safe: [],
    outDir: path.resolve(PROMO_ROOT, "out/stills"),
    outFile: "",
    audioFile: "",
    posterOut: "",
    posterIn: "",
    posterTime: 18.8,
    workers: Math.min(8, Math.max(2, Math.floor((os.cpus().length || 8) / 2))),
    start: 0.0,
    end: 20.0,
    audit: false
  };
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--mode" && argv[i + 1]) o.mode = argv[++i];
    else if (a === "--page" && argv[i + 1]) {
      const p = argv[++i];
      o.pagePath = p.startsWith("/") ? p : "/" + p;
    }
    else if (a === "--width" && argv[i + 1]) o.width = Math.max(1, parseInt(argv[++i], 10));
    else if (a === "--height" && argv[i + 1]) o.height = Math.max(1, parseInt(argv[++i], 10));
    else if (a === "--qa-preset" && argv[i + 1]) o.qaPreset = argv[++i];
    else if (a === "--cuts" && argv[i + 1]) o.cuts = argv[++i].split(",").map(Number);
    else if (a === "--times" && argv[i + 1]) o.times = argv[++i].split(",").map(Number);
    else if (a === "--safe" && argv[i + 1]) o.safe = argv[++i].split(",").map(Number);
    else if (a === "--out-dir" && argv[i + 1]) o.outDir = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--out-file" && argv[i + 1]) o.outFile = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--audio" && argv[i + 1]) o.audioFile = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--poster-out" && argv[i + 1]) o.posterOut = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--poster-in" && argv[i + 1]) o.posterIn = path.resolve(process.cwd(), argv[++i]);
    else if (a === "--poster-time" && argv[i + 1]) o.posterTime = parseFloat(argv[++i]);
    else if (a === "--workers" && argv[i + 1]) o.workers = Math.max(1, parseInt(argv[++i], 10));
    else if (a === "--start" && argv[i + 1]) o.start = parseFloat(argv[++i]);
    else if (a === "--end" && argv[i + 1]) o.end = parseFloat(argv[++i]);
    else if (a === "--audit") o.audit = true;
  }
  return o;
}

function startServer() {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const p = decodeURIComponent(new URL(req.url, "http://127.0.0.1").pathname);
      const isSys = p.startsWith("/sysfonts/");
      const isBrand = p.startsWith("/brand/");
      const file = isSys
        ? path.resolve(SYS_FONTS_DIR, p.slice(10))
        : isBrand
          ? path.resolve(BRAND_DIR, p.slice(7))
          : path.resolve(PROMO_ROOT, p.replace(/^\/+/, ""));
      const root = isSys ? SYS_FONTS_DIR : (isBrand ? BRAND_DIR : PROMO_ROOT);
      if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
        res.writeHead(404); res.end("Not Found: " + p); return;
      }
      res.writeHead(200, { "Content-Type": MIME[path.extname(file).toLowerCase()] || "application/octet-stream", "Cache-Control": "no-cache" });
      fs.createReadStream(file).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => resolve({ server, base: `http://127.0.0.1:${server.address().port}` }));
  });
}

function launchBrowser() {
  return chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: ["--disable-gpu", "--disable-dev-shm-usage", "--font-render-hinting=none", "--force-color-profile=srgb", "--hide-scrollbars"]
  });
}

async function openPage(browser, base, opts) {
  const context = await browser.newContext({ viewport: { width: opts.width, height: opts.height }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.on("pageerror", (e) => console.error("[pageerror]", e));
  page.on("console", (m) => { if (m.type() === "error") console.error("[console]", m.text()); });
  await page.goto(base + opts.pagePath, { waitUntil: "networkidle" });
  await page.evaluate(() => window.setSafeZone(false));
  await page.evaluate(() => window.seek(0));
  return { context, page };
}

function stamp(t) { return t.toFixed(2).replace(".", "p"); }

async function inspectBounds(page) {
  return page.evaluate(() => {
    const items = [];
    const round1 = (v) => Math.round(v * 10) / 10;
    const vw = window.innerWidth, vh = window.innerHeight;
    const safe = window.SAFE_RECT || null;
    const pushRect = (selector, id, text, r, skipOffscreen) => {
      if (!r || (r.width === 0 && r.height === 0)) return;
      if (skipOffscreen && (r.right <= 0 || r.left >= vw || r.bottom <= 0 || r.top >= vh)) return;
      items.push({
        selector,
        id: id || "",
        text: (text || "").trim().slice(0, 24),
        left: round1(r.left),
        top: round1(r.top),
        right: round1(r.right),
        bottom: round1(r.bottom)
      });
    };
    const isVis = (el) => {
      if (!el) return false;
      const st = getComputedStyle(el);
      if (st.display === "none" || parseFloat(st.opacity || "1") < 0.02) return false;
      let cur = el.parentElement;
      while (cur && cur !== document.body) {
        const pst = getComputedStyle(cur);
        if (pst.display === "none" || parseFloat(pst.opacity || "1") < 0.02) return false;
        cur = cur.parentElement;
      }
      return true;
    };

    for (const titleEl of document.querySelectorAll(".title")) {
      if (!isVis(titleEl)) continue;
      const visSpans = Array.from(titleEl.querySelectorAll(".mask-glyph")).filter(isVis);
      if (visSpans.length === 0) continue;
      let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
      for (const sp of visSpans) {
        const sr = sp.getBoundingClientRect();
        l = Math.min(l, sr.left); t = Math.min(t, sr.top);
        r = Math.max(r, sr.right); b = Math.max(b, sr.bottom);
      }
      pushRect(".title", titleEl.id, titleEl.textContent, { left: l, top: t, right: r, bottom: b, width: r - l, height: b - t });
    }

    const slot = document.querySelector("#paper-wrap #eq-slot");
    if (isVis(slot)) {
      const activeSvg = Array.from(slot.querySelectorAll("svg")).find((s) => getComputedStyle(s).display !== "none");
      const firstPath = activeSvg && activeSvg.querySelector("path");
      const fill = firstPath && firstPath.getAttribute("fill");
      if (fill && fill !== "rgba(0,0,0,0)") {
        pushRect("#eq-slot", "eq-slot", "eq(3.1)", slot.getBoundingClientRect());
      }
    }

    const s5w = document.getElementById("shot5-word");
    if (isVis(s5w) && s5w.firstChild) {
      const range = document.createRange();
      range.selectNodeContents(s5w);
      pushRect("#shot5-word", "shot5-word", s5w.textContent, range.getBoundingClientRect());
    }

    const s6f = document.getElementById("shot6-formula");
    if (isVis(s6f)) {
      const anyPathVis = Array.from(s6f.querySelectorAll("path")).some(
        (p) => parseFloat(p.style.strokeOpacity || "0") > 0.02 || parseFloat(p.style.fillOpacity || "0") > 0.02
      );
      if (anyPathVis) pushRect("#shot6-formula", "shot6-formula", "eq(3.1)", s6f.getBoundingClientRect());
    }

    for (const sel of [
      "#tile", "#ribbon-card", ".hero-card",
      "#t-can-underline", "#editor-card", "#shot3-save-pill",
      "#shot4-tag", "#shot5-doc",
      "#chat-card", "#chat-pdf", "#chat-msg1", "#chat-msg2", "#chat-msg3",
      "#product-flow", "#product-headline",
      "#p-doc", "#o-lockup", "#t6tag",
      '#paper-wrap [data-eq="3.1"] .number', '#paper-wrap [data-anim="xref"]'
    ]) {
      const skipOff = sel.startsWith("#paper-wrap");
      // 横屏的论文页是面板内的文档内容，允许被面板裁切；标题安全区只管版式元素。
      if (safe && skipOff) continue;
      for (const node of document.querySelectorAll(sel)) {
        if (!isVis(node)) continue;
        pushRect(sel, node.id || "", node.textContent, node.getBoundingClientRect(), skipOff);
      }
    }

    const violations = [];
    for (const it of items) {
      if (safe) {
        if (it.left < safe.left || it.right > safe.right || it.top < safe.top || it.bottom > safe.bottom) {
          violations.push({ reason: "title-safezone", item: it });
        }
      } else {
        if (it.top < 250 || it.bottom > 1536) violations.push({ reason: "vertical-bounds", item: it });
        if (it.bottom > 960 && it.right > 940) violations.push({ reason: "lower-right-safezone", item: it });
      }
    }
    return { items, violations };
  });
}

async function renderStyleStills(page, opts) {
  fs.mkdirSync(opts.outDir, { recursive: true });
  const jobs = opts.times.map((t) => ({ t, safe: false })).concat(opts.safe.map((t) => ({ t, safe: true })));
  let totalViolations = 0;
  for (const job of jobs) {
    await page.evaluate((s) => window.setSafeZone(s), job.safe);
    await page.evaluate((t) => window.seek(t), job.t);
    const out = path.join(opts.outDir, `still-${stamp(job.t)}s${job.safe ? "-safezone" : ""}.png`);
    await page.screenshot({ path: out, type: "png" });
    console.log(`[stills] t=${job.t.toFixed(3)} safe=${job.safe} -> ${out}`);
    if (opts.audit && !job.safe) {
      const report = await inspectBounds(page);
      console.log(JSON.stringify({ t: job.t, ...report }, null, 2));
      totalViolations += report.violations.length;
    }
  }
  if (opts.audit && totalViolations > 0) {
    console.error(`[audit] found ${totalViolations} safe-zone violation(s)`);
    process.exitCode = 1;
  }
}

async function renderQaFrames(page, opts) {
  const framesDir = path.join(opts.outDir, "frames");
  fs.mkdirSync(framesDir, { recursive: true });
  await page.evaluate(() => window.setSafeZone(false));

  const landscapeQaSpecs = [
    { frame: 15, role: "shot1-intro", audit: true },
    { frame: 45, role: "shot1-dblclick", audit: false },
    { frame: 75, role: "shot1-cant-settle", audit: true },
    { frame: 120, role: "chat-open", audit: false },
    { frame: 135, role: "chat-pdf", audit: true },
    { frame: 160, role: "chat-msg1", audit: true },
    { frame: 190, role: "chat-teacher", audit: true },
    { frame: 285, role: "chat-reply", audit: true },
    { frame: 330, role: "chat-thought", audit: true },
    { frame: 405, role: "chat-exit", audit: false },
    { frame: 450, role: "product-flow", audit: true },
    { frame: 495, role: "editor-open", audit: true },
    { frame: 510, role: "editor-typing", audit: true },
    { frame: 540, role: "editor-saved", audit: true },
    { frame: 570, role: "writeback-fly", audit: false },
    { frame: 600, role: "writeback-land", audit: true },
    { frame: 630, role: "writeback-settle", audit: true },
    { frame: 660, role: "platform-windows", audit: true },
    { frame: 690, role: "platform-wps", audit: true },
    { frame: 720, role: "outro-lockup", audit: true },
    { frame: 786, role: "poster", audit: true },
    { frame: 839, role: "end", audit: false }
  ];

  const qaSpecs = opts.qaPreset === "landscape" ? landscapeQaSpecs : [
    { frame: 36, role: "shot1-intro", audit: true },
    { frame: 60, role: "shot1-dblclick", audit: false },
    { frame: 84, role: "shot1-cant-settle", audit: true },
    { frame: 104, role: "cut3p5-prev", audit: false },
    { frame: 105, role: "interval-start", audit: false },
    { frame: 112, role: "interval-mid-black", audit: false },
    { frame: 119, role: "cut04s-prev", audit: false },
    { frame: 120, role: "cut04s-drop", audit: false },
    { frame: 132, role: "shot2-card1", audit: true },
    { frame: 147, role: "shot2-card2-latex", audit: true },
    { frame: 168, role: "shot2-cards-settle", audit: true },
    { frame: 204, role: "shot2-cards-hold-end", audit: true },
    { frame: 209, role: "cut07s-prev", audit: false },
    { frame: 210, role: "cut07s-next", audit: false },
    { frame: 225, role: "shot3-click", audit: false },
    { frame: 249, role: "shot3-can-settle", audit: true },
    { frame: 269, role: "cut09s-prev", audit: false },
    { frame: 270, role: "cut09s-next", audit: false },
    { frame: 288, role: "shot4-edit-semi", audit: true },
    { frame: 300, role: "shot4-edit-comma", audit: true },
    { frame: 309, role: "shot4-edit-sigma", audit: true },
    { frame: 318, role: "shot4-saved", audit: true },
    { frame: 329, role: "cut11s-prev", audit: false },
    { frame: 330, role: "cut11s-next", audit: false },
    { frame: 345, role: "shot5-flyback", audit: false },
    { frame: 366, role: "shot5-land-pulse", audit: true },
    { frame: 396, role: "shot5-settle", audit: true },
    { frame: 426, role: "shot6-windows", audit: true },
    { frame: 441, role: "shot6-linux", audit: true },
    { frame: 462, role: "shot6-wps", audit: true },
    { frame: 501, role: "shot7-stroke", audit: false },
    { frame: 528, role: "shot7-brand", audit: true },
    { frame: 564, role: "shot7-poster-settle", audit: true },
    { frame: 599, role: "end-black", audit: false }
  ];

  const manifest = [];
  const violations = [];

  for (let i = 0; i < qaSpecs.length; i++) {
    const sp = qaSpecs[i];
    const t = sp.frame / 30.0;
    await page.evaluate((sec) => window.seek(sec), t);
    const fileName = `${String(i + 1).padStart(2, "0")}-f${String(sp.frame).padStart(3, "0")}-${sp.role}.png`;
    const filePath = path.join(framesDir, fileName);
    await page.screenshot({ path: filePath, type: "png" });

    if (sp.audit) {
      const report = await inspectBounds(page);
      for (const v of report.violations) {
        violations.push({ frame: sp.frame, t: Number(t.toFixed(4)), role: sp.role, ...v });
      }
    }
    manifest.push({ index: i + 1, frame: sp.frame, t_s: Number(t.toFixed(4)), role: sp.role, file: fileName });
  }

  const manifestPath = path.join(opts.outDir, "qa-manifest.json");
  fs.writeFileSync(manifestPath, JSON.stringify({ frames: manifest, violations }, null, 2));
  console.log(`[qa] rendered ${manifest.length} frames -> ${framesDir}`);
  if (violations.length > 0) {
    console.error("[qa] safe-zone violations:", JSON.stringify(violations, null, 2));
    process.exitCode = 1;
  } else {
    console.log("[qa] all settle frames passed safe-zone audit.");
  }
}

function openFfmpegPipe(args) {
  const proc = spawn(FFMPEG_PATH, args, { stdio: ["pipe", "inherit", "inherit"] });
  const done = new Promise((resolve, reject) => {
    proc.on("error", reject);
    proc.on("close", (code) => { if (code === 0) resolve(); else reject(new Error(`FFmpeg exited with code ${code}`)); });
  });
  return { proc, done };
}

function writeChunk(stream, buffer) {
  return new Promise((resolve, reject) => {
    const ok = stream.write(buffer, (err) => { if (err) reject(err); });
    if (ok) resolve();
    else stream.once("drain", resolve);
  });
}

async function renderDraft30Fps(page, opts) {
  const fps = 30;
  const startFrame = Math.round(opts.start * fps);
  const endFrame = Math.round(opts.end * fps);
  const totalFrames = endFrame - startFrame;
  await page.evaluate(() => window.setSafeZone(false));

  const outFile = opts.outFile || path.resolve(PROMO_ROOT, "out/draft-30fps.mp4");
  fs.mkdirSync(path.dirname(outFile), { recursive: true });
  const audioPath = opts.audioFile || (opts.start === 0 && opts.end === 20 && fs.existsSync(DEFAULT_AUDIO_PATH) ? DEFAULT_AUDIO_PATH : "");

  const ffArgs = ["-y", "-f", "image2pipe", "-framerate", String(fps), "-c:v", "png", "-i", "-"];
  if (audioPath) ffArgs.push("-i", audioPath);
  ffArgs.push("-c:v", "libx264", "-preset", "medium", "-crf", "16", "-pix_fmt", "yuv420p", "-profile:v", "high");
  if (audioPath) ffArgs.push("-c:a", "aac", "-b:a", "320k", "-ar", "48000", "-ac", "2", "-frames:v", String(totalFrames), "-shortest");
  ffArgs.push("-movflags", "+faststart", outFile);

  const { proc, done } = openFfmpegPipe(ffArgs);
  for (let f = startFrame; f < endFrame; f++) {
    const t = f / fps;
    await page.evaluate((sec) => window.seek(sec), t);
    const buf = await page.screenshot({ type: "png" });
    await writeChunk(proc.stdin, buf);
    if ((f - startFrame + 1) % 60 === 0 || f + 1 === endFrame) {
      console.log(`[draft 30fps] ${f - startFrame + 1}/${totalFrames} (t=${t.toFixed(3)}s)`);
    }
  }
  proc.stdin.end();
  await done;
  console.log(`[draft 30fps] saved video -> ${outFile}`);
}

function clampSubframeToCut(centerT, subT, cuts, duration) {
  if (centerT >= duration - 0.001) return duration;
  for (let i = 0; i < cuts.length - 1; i++) {
    if (centerT >= cuts[i] - 1e-9 && centerT < cuts[i + 1] - 1e-9) {
      return Math.max(cuts[i], Math.min(cuts[i + 1] - 1e-5, subT));
    }
  }
  return Math.max(0, Math.min(duration, subT));
}

function runFfmpegArgs(args) {
  return new Promise((resolve, reject) => {
    const proc = spawn(FFMPEG_PATH, args, { stdio: ["ignore", "inherit", "inherit"] });
    proc.on("error", reject);
    proc.on("close", (code) => { if (code === 0) resolve(); else reject(new Error(`FFmpeg exited with code ${code}`)); });
  });
}

async function renderPoster(page, opts) {
  const out = opts.posterOut || path.resolve(PROMO_ROOT, "out/poster.jpg");
  fs.mkdirSync(path.dirname(out), { recursive: true });
  await page.evaluate(() => window.setSafeZone(false));
  await page.evaluate((sec) => window.seek(sec), opts.posterTime);
  await page.screenshot({ path: out, type: "jpeg", quality: 96 });
  console.log(`[poster] t=${opts.posterTime.toFixed(3)}s -> ${out}`);
}

async function renderSubframe180FpsParallel(base, firstPage, opts) {
  const outFps = 60;
  const shutterOffset = 1.0 / 240.0;
  const startFrame = Math.round(opts.start * outFps);
  const endFrame = Math.round(opts.end * outFps);
  const totalOutFrames = endFrame - startFrame;

  if (opts.posterOut && !opts.posterIn) {
    fs.mkdirSync(path.dirname(opts.posterOut), { recursive: true });
    await firstPage.evaluate((sec) => window.seek(sec), opts.posterTime);
    await firstPage.screenshot({ path: opts.posterOut, type: "jpeg", quality: 96 });
    console.log(`[poster] t=${opts.posterTime.toFixed(3)}s -> ${opts.posterOut}`);
  }

  const tmpSubDir = opts.outFile
    ? path.join(os.tmpdir(), `mt-promo-v2-subframes-${startFrame}-${endFrame}`)
    : opts.outDir;
  fs.mkdirSync(tmpSubDir, { recursive: true });

  const workerCount = Math.min(opts.workers, totalOutFrames);
  const extraBrowsers = [];
  const workerPages = [firstPage];
  for (let w = 1; w < workerCount; w++) {
    const b = await launchBrowser();
    extraBrowsers.push(b);
    const slot = await openPage(b, base, opts);
    workerPages.push(slot.page);
  }
  console.log(`[subframe 180fps] launched ${workerPages.length} Chrome workers -> ${tmpSubDir}`);

  let nextAssignK = startFrame;
  let finishedK = 0;

  try {
    await Promise.all(workerPages.map(async (wPage) => {
      while (true) {
        if (nextAssignK >= endFrame) break;
        const k = nextAssignK++;
        const localIdx = k - startFrame;
        const f0 = path.join(tmpSubDir, `subframe-${String(localIdx * 3).padStart(6, "0")}.png`);
        const f1 = path.join(tmpSubDir, `subframe-${String(localIdx * 3 + 1).padStart(6, "0")}.png`);
        const f2 = path.join(tmpSubDir, `subframe-${String(localIdx * 3 + 2).padStart(6, "0")}.png`);
        const files = [f0, f1, f2];
        if (fs.existsSync(f0) && fs.statSync(f0).size > 1024 &&
            fs.existsSync(f1) && fs.statSync(f1).size > 1024 &&
            fs.existsSync(f2) && fs.statSync(f2).size > 1024) {
          finishedK++;
          continue;
        }
        const centerT = k / outFps;
        const subTimes = [
          clampSubframeToCut(centerT, centerT - shutterOffset, opts.cuts, opts.end),
          centerT,
          clampSubframeToCut(centerT, centerT + shutterOffset, opts.cuts, opts.end),
        ];
        for (let s = 0; s < 3; s++) {
          await wPage.evaluate((sec) => window.seek(sec), subTimes[s]);
          const tmpFile = files[s] + ".part";
          await wPage.screenshot({ path: tmpFile, type: "png" });
          fs.renameSync(tmpFile, files[s]);
        }
        finishedK++;
        if (finishedK % 100 === 0 || finishedK === totalOutFrames) {
          console.log(`[subframe render] ${finishedK}/${totalOutFrames} output frames`);
        }
      }
    }));
  } finally {
    for (const b of extraBrowsers) await b.close();
  }

  if (!opts.outFile) return;

  fs.mkdirSync(path.dirname(opts.outFile), { recursive: true });
  const audioPath = opts.audioFile || (opts.start === 0 && opts.end === 20 && fs.existsSync(DEFAULT_AUDIO_PATH) ? DEFAULT_AUDIO_PATH : "");
  const ffArgs = ["-y", "-framerate", "180", "-i", path.join(tmpSubDir, "subframe-%06d.png")];
  let nextInputIdx = 1, posterInputIdx = -1, audioInputIdx = -1;
  const posterPath = opts.posterIn || opts.posterOut;
  if (posterPath) { posterInputIdx = nextInputIdx++; ffArgs.push("-i", posterPath); }
  if (audioPath) { audioInputIdx = nextInputIdx++; ffArgs.push("-i", audioPath); }

  const baseMixFilter = "tmix=frames=3:weights='1 1 1',select='eq(mod(n\\,3)\\,2)',setpts=N/60/TB";
  if (posterInputIdx >= 0) {
    ffArgs.push(
      "-filter_complex",
      `[0:v]${baseMixFilter},format=rgb24[vid];[${posterInputIdx}:v]format=rgb24[pst];[vid][pst]overlay=x=0:y=0:enable='eq(n\\,0)':eof_action=pass,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[vout]`,
      "-map", "[vout]"
    );
  } else {
    ffArgs.push("-vf", `${baseMixFilter},scale=out_color_matrix=bt709:out_range=tv,format=yuv420p`, "-map", "0:v");
  }
  if (audioInputIdx >= 0) ffArgs.push("-map", `${audioInputIdx}:a`);
  ffArgs.push(
    "-r", "60", "-frames:v", String(totalOutFrames), "-c:v", "libx264", "-preset", "slow", "-crf", "14",
    "-pix_fmt", "yuv420p", "-profile:v", "high", "-colorspace", "bt709", "-color_primaries", "bt709",
    "-color_trc", "bt709", "-color_range", "tv"
  );
  if (audioInputIdx >= 0) ffArgs.push("-c:a", "aac", "-b:a", "320k", "-ar", "48000", "-ac", "2", "-shortest");
  ffArgs.push("-movflags", "+faststart", opts.outFile);

  await runFfmpegArgs(ffArgs);
  fs.rmSync(tmpSubDir, { recursive: true, force: true });
  console.log(`[subframe 180fps] saved final video -> ${opts.outFile}`);
}

async function main() {
  const opts = parseArgs(process.argv);
  const { server, base } = await startServer();
  let browser;
  try {
    browser = await launchBrowser();
    const { page } = await openPage(browser, base, opts);
    if (opts.mode === "stills") await renderStyleStills(page, opts);
    else if (opts.mode === "qa") await renderQaFrames(page, opts);
    else if (opts.mode === "poster") await renderPoster(page, opts);
    else if (opts.mode === "draft") await renderDraft30Fps(page, opts);
    else if (opts.mode === "subframe" || opts.mode === "final") await renderSubframe180FpsParallel(base, page, opts);
    else throw new Error(`Unsupported mode: ${opts.mode}`);
  } finally {
    if (browser) await browser.close();
    server.close();
  }
}

main().catch((e) => { console.error(e); process.exit(1); });
