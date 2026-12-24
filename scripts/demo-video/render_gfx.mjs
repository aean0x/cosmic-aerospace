import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const GFX_DIR = "/workspace/aero-demo/gfx", PORT = 9244;
const chrome = spawn("/usr/bin/google-chrome", ["--headless=new", "--no-sandbox", "--disable-gpu-sandbox", "--disable-dev-shm-usage", "--window-size=1920,1080", "--force-device-scale-factor=1", "--remote-debugging-port=" + PORT, "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitForWs() {
  for (let i = 0; i < 60; i++) {
    try { const p = (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === "page"); if (p?.webSocketDebuggerUrl) return p.webSocketDebuggerUrl; } catch {}
    await sleep(150);
  }
  throw new Error("Chrome CDP did not start");
}

const connectCDP = (wsUrl) => new Promise((resolve, reject) => {
  const ws = new WebSocket(wsUrl), pending = new Map(); let id = 0;
  ws.addEventListener("open", () => resolve({
    send: (method, params = {}) => new Promise((res, rej) => { const cid = ++id; pending.set(cid, { res, rej }); ws.send(JSON.stringify({ id: cid, method, params })); }),
    close: () => ws.close(),
  }));
  ws.addEventListener("message", (ev) => {
    const m = JSON.parse(ev.data.toString()), p = m.id && pending.get(m.id);
    if (p) { pending.delete(m.id); m.error ? p.rej(new Error(m.error.message)) : p.res(m.result); }
  });
  ws.addEventListener("error", reject);
});

const calloutHtml = ({ num, title, subtitle, align }) => `<!doctype html><html><head><meta charset="utf-8"><style>*{box-sizing:border-box;margin:0;padding:0}html,body{width:1920px;height:1080px;background:transparent;overflow:hidden;font-family:-apple-system,"Segoe UI","Inter",system-ui,sans-serif}.pill{position:fixed;top:44px;${align === "right" ? "right" : "left"}:52px;display:flex;align-items:center;gap:18px;padding:16px 26px 16px 18px;border-radius:16px;background:linear-gradient(180deg,rgba(24,46,86,.84) 0%,rgba(11,22,46,.88) 100%);border:1.5px solid rgba(190,232,255,.52);box-shadow:0 14px 36px rgba(4,10,26,.5),0 0 0 1px rgba(10,20,40,.45),inset 0 1px 0 rgba(255,255,255,.55),inset 0 18px 26px rgba(145,214,255,.14);max-width:760px}.badge{width:44px;height:44px;border-radius:12px;flex-shrink:0;display:flex;align-items:center;justify-content:center;background:linear-gradient(180deg,#52c6ff 0%,#1678d6 100%);border:1px solid rgba(225,246,255,.78);box-shadow:0 4px 14px rgba(24,134,240,.48),inset 0 1px 0 rgba(255,255,255,.75);font-size:18px;font-weight:800;color:#fff}.text{display:flex;flex-direction:column;gap:3px}.title{font-size:23px;font-weight:700;color:#fff;letter-spacing:-.01em;line-height:1.18}.sub{font-size:15.5px;font-weight:500;color:rgba(206,232,255,.88);line-height:1.25}</style></head><body><div class="pill"><div class="badge">${num}</div><div class="text"><div class="title">${title}</div><div class="sub">${subtitle}</div></div></div></body></html>`;

async function renderVideo(cdp, htmlPath, outMp4, dur = 3.6, fps = 60) {
  const dir = path.join(GFX_DIR, path.basename(outMp4, ".mp4") + "_frames");
  fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true });
  await cdp.send("Page.navigate", { url: "file://" + htmlPath }); await sleep(350);
  for (let i = 0; i < Math.round(dur * fps); i++) {
    await cdp.send("Runtime.evaluate", { expression: `window.__setTime(${(i / fps).toFixed(4)})` });
    const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(dir, `f_${String(i).padStart(4, "0")}.png`), Buffer.from(data, "base64"));
  }
  await new Promise((res, rej) => spawn("ffmpeg", ["-y", "-framerate", String(fps), "-i", path.join(dir, "f_%04d.png"), "-c:v", "libx264", "-preset", "medium", "-crf", "15", "-pix_fmt", "yuv420p", outMp4], { stdio: "ignore" }).on("exit", (c) => c === 0 ? res() : rej(new Error("ffmpeg exit " + c))));
  fs.rmSync(dir, { recursive: true, force: true }); console.log("Rendered", outMp4);
}

try {
  const cdp = await connectCDP(await waitForWs());
  await cdp.send("Page.enable");
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
  for (const n of ["intro", "outro"]) await renderVideo(cdp, path.join(GFX_DIR, `${n}.html`), path.join(GFX_DIR, `${n}.mp4`));
  const callouts = [
    ["01", "Full-Width 40px Aero Taskbar", "300ms Start orb glow crossfade & glass tray widgets", "left"],
    ["02", "Grouped Multi-Window Previews", "Live Win7 thumbnail strip, Aero Peek & group reorder", "left"],
    ["03", "Browser Aero Chrome & Live Glass", "Real-time backdrop blur, reflection shimmer & corner glow", "left"],
    ["04", "Jump Lists & Tray Applets", "Authentic Win7 drop shadows & uniform taskbar offset", "left"],
    ["05", "Start Menu v2", "Live window & sidebar resizing, instant search & launch", "right"],
  ];
  for (let i = 0; i < callouts.length; i++) {
    const [num, title, subtitle, align] = callouts[i], outPng = path.join(GFX_DIR, `callout_${i + 1}.png`), hp = outPng.replace(".png", ".html");
    fs.writeFileSync(hp, calloutHtml({ num, title, subtitle, align }));
    await cdp.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
    await cdp.send("Page.navigate", { url: "file://" + hp }); await sleep(250);
    fs.writeFileSync(outPng, Buffer.from((await cdp.send("Page.captureScreenshot", { format: "png", omitBackground: true })).data, "base64"));
    await cdp.send("Emulation.setDefaultBackgroundColorOverride"); console.log("Rendered", outPng);
  }
  cdp.close();
} finally { chrome.kill(); }
