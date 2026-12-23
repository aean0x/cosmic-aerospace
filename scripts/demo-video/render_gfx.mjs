import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const GFX_DIR = "/workspace/aero-demo/gfx";
const PORT = 9244;
const chrome = spawn("/usr/bin/google-chrome", [
  "--headless=new", "--no-sandbox", "--disable-gpu-sandbox", "--disable-dev-shm-usage",
  "--window-size=1920,1080", "--force-device-scale-factor=1",
  "--remote-debugging-port=" + PORT, "about:blank",
], { stdio: "ignore" });

async function waitForWs() {
  for (let i = 0; i < 60; i++) {
    try {
      const r = await fetch("http://127.0.0.1:" + PORT + "/json/list");
      const list = await r.json();
      const page = list.find((t) => t.type === "page");
      if (page?.webSocketDebuggerUrl) return page.webSocketDebuggerUrl;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error("Chrome CDP did not start");
}

function connectCDP(wsUrl) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(wsUrl);
    let id = 0;
    const pending = new Map();
    ws.addEventListener("open", () => resolve({
      send(method, params = {}) {
        const cid = ++id;
        return new Promise((res, rej) => {
          pending.set(cid, { res, rej });
          ws.send(JSON.stringify({ id: cid, method, params }));
        });
      },
      close() { ws.close(); },
    }));
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(ev.data.toString());
      if (msg.id && pending.has(msg.id)) {
        const { res, rej } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) rej(new Error(msg.error.message));
        else res(msg.result);
      }
    });
    ws.addEventListener("error", reject);
  });
}

function calloutHtml({ num, title, subtitle, align }) {
  const pos = align === "right" ? "top: 44px; right: 52px;" : "top: 44px; left: 52px;";
  return '<!doctype html><html><head><meta charset="utf-8"><style>' +
    '* { box-sizing: border-box; margin: 0; padding: 0; }' +
    'html, body { width: 1920px; height: 1080px; background: transparent; overflow: hidden; font-family: -apple-system, "Segoe UI", "Inter", system-ui, sans-serif; }' +
    '.pill { position: fixed; ' + pos + ' display: flex; align-items: center; gap: 18px; padding: 16px 26px 16px 18px; border-radius: 16px;' +
    ' background: linear-gradient(180deg, rgba(24, 46, 86, 0.84) 0%, rgba(11, 22, 46, 0.88) 100%);' +
    ' border: 1.5px solid rgba(190, 232, 255, 0.52);' +
    ' box-shadow: 0 14px 36px rgba(4, 10, 26, 0.50), 0 0 0 1px rgba(10, 20, 40, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.55), inset 0 18px 26px rgba(145, 214, 255, 0.14);' +
    ' max-width: 760px; }' +
    '.badge { width: 44px; height: 44px; border-radius: 12px; flex-shrink: 0; display: flex; align-items: center; justify-content: center;' +
    ' background: linear-gradient(180deg, #52c6ff 0%, #1678d6 100%); border: 1px solid rgba(225, 246, 255, 0.78);' +
    ' box-shadow: 0 4px 14px rgba(24, 134, 240, 0.48), inset 0 1px 0 rgba(255,255,255,0.75); font-size: 18px; font-weight: 800; color: #fff; }' +
    '.text { display: flex; flex-direction: column; gap: 3px; }' +
    '.title { font-size: 23px; font-weight: 700; color: #ffffff; letter-spacing: -0.01em; line-height: 1.18; }' +
    '.sub { font-size: 15.5px; font-weight: 500; color: rgba(206, 232, 255, 0.88); line-height: 1.25; }' +
    '</style></head><body><div class="pill"><div class="badge">' + num + '</div><div class="text"><div class="title">' + title + '</div><div class="sub">' + subtitle + '</div></div></div></body></html>';
}

async function renderVideo(cdp, htmlPath, outMp4, durationSec = 3.6, fps = 60) {
  const framesDir = path.join(GFX_DIR, path.basename(outMp4, ".mp4") + "_frames");
  fs.rmSync(framesDir, { recursive: true, force: true });
  fs.mkdirSync(framesDir, { recursive: true });
  await cdp.send("Page.navigate", { url: "file://" + htmlPath });
  await new Promise((r) => setTimeout(r, 350));

  const totalFrames = Math.round(durationSec * fps);
  for (let i = 0; i < totalFrames; i++) {
    const t = i / fps;
    await cdp.send("Runtime.evaluate", { expression: "window.__setTime(" + t.toFixed(4) + ")" });
    const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(framesDir, "f_" + String(i).padStart(4, "0") + ".png"), Buffer.from(data, "base64"));
  }
  await new Promise((resolve, reject) => {
    const ff = spawn("ffmpeg", [
      "-y", "-framerate", String(fps), "-i", path.join(framesDir, "f_%04d.png"),
      "-c:v", "libx264", "-preset", "medium", "-crf", "15", "-pix_fmt", "yuv420p", outMp4,
    ], { stdio: "ignore" });
    ff.on("exit", (code) => (code === 0 ? resolve() : reject(new Error("ffmpeg exit " + code))));
  });
  fs.rmSync(framesDir, { recursive: true, force: true });
  console.log("Rendered", outMp4);
}

async function renderCalloutPng(cdp, spec, outPng) {
  const htmlPath = outPng.replace(".png", ".html");
  fs.writeFileSync(htmlPath, calloutHtml(spec));
  await cdp.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
  await cdp.send("Page.navigate", { url: "file://" + htmlPath });
  await new Promise((r) => setTimeout(r, 250));
  const { data } = await cdp.send("Page.captureScreenshot", { format: "png", omitBackground: true });
  fs.writeFileSync(outPng, Buffer.from(data, "base64"));
  await cdp.send("Emulation.setDefaultBackgroundColorOverride");
  console.log("Rendered", outPng);
}

try {
  const wsUrl = await waitForWs();
  const cdp = await connectCDP(wsUrl);
  await cdp.send("Page.enable");
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });

  await renderVideo(cdp, path.join(GFX_DIR, "intro.html"), path.join(GFX_DIR, "intro.mp4"), 3.6, 60);
  await renderVideo(cdp, path.join(GFX_DIR, "outro.html"), path.join(GFX_DIR, "outro.mp4"), 3.6, 60);

  const callouts = [
    { num: "01", title: "Full-Width 40px Aero Taskbar", subtitle: "300ms Start orb glow crossfade & glass tray widgets", align: "left" },
    { num: "02", title: "Grouped Multi-Window Previews", subtitle: "Live Win7 thumbnail strip, Aero Peek & group reorder", align: "left" },
    { num: "03", title: "Browser Aero Chrome & Live Glass", subtitle: "Real-time backdrop blur, reflection shimmer & corner glow", align: "left" },
    { num: "04", title: "Jump Lists & Tray Applets", subtitle: "Authentic Win7 drop shadows & uniform taskbar offset", align: "left" },
    { num: "05", title: "Start Menu v2", subtitle: "Live window & sidebar resizing, instant search & launch", align: "right" },
  ];
  for (let i = 0; i < callouts.length; i++) {
    await renderCalloutPng(cdp, callouts[i], path.join(GFX_DIR, "callout_" + (i + 1) + ".png"));
  }
  cdp.close();
} finally {
  chrome.kill();
}
