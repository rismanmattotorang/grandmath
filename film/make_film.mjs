// Renders the film from the real lessons and from pictures of the real app.
// usage: node film/make_film.mjs <folder with pictures> <out.mp4> [frames a second] [second,second,... for single pictures]
// Needs `npm run build`, Playwright, ffmpeg, and the pictures that desktop/check_*.py take with GM_SCALE=2.
import { createRequire } from "module"; const { chromium } = createRequire(import.meta.url)("playwright");
import http from "http"; import fs from "fs"; import path from "path"; import { spawn } from "child_process"; import { once } from "events";
const [shots, out, rate = "30", only] = process.argv.slice(2); const root = path.resolve(import.meta.dirname, "..");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".png": "image/png", ".ttf": "font/ttf", ".wasm": "application/wasm", ".woff2": "font/woff2" };
const server = http.createServer((q, r) => { const url = decodeURIComponent(q.url.split("?")[0]);
  const file = url.startsWith("/shots/") ? path.join(shots, url.slice(7)) : path.join(root, url);
  fs.readFile(file, (e, d) => e ? r.writeHead(404).end() : r.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" }).end(d)); }).listen(0, "127.0.0.1"); await once(server, "listening");
const browser = await chromium.launch(); const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
page.on("pageerror", e => { console.error(e.message); process.exitCode = 1; });
await page.goto(`http://127.0.0.1:${server.address().port}/film/film.html`); await page.evaluate(() => window.load());
const length = await page.evaluate(() => window.LENGTH);
if (only) for (const t of only.split(",").map(Number)) { await page.evaluate(t => window.frameAt(t), t); await page.screenshot({ path: `${out}-${t}.png` }); }
else {
  const film = spawn("ffmpeg", ["-y", "-loglevel", "error", "-f", "image2pipe", "-c:v", "mjpeg", "-framerate", rate, "-i", "-", "-c:v", "libx264", "-preset", "slow", "-crf", "19", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out], { stdio: ["pipe", "inherit", "inherit"] });
  for (let n = 0; n < length * rate; n++) { await page.evaluate(t => window.frameAt(t), n / rate); if (!film.stdin.write(await page.screenshot({ type: "jpeg", quality: 95 }))) await once(film.stdin, "drain"); if (n % 300 == 0) console.log(n); }
  film.stdin.end(); await once(film, "close");
}
await browser.close(); server.close();
