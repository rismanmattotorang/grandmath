// Opens every page of the built website: broken links, errors, sideways scrolling, and what axe-core finds.
// usage: node site/check.mjs <folder> [folder for pictures]    Needs Playwright.
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";

const require = createRequire(import.meta.url), { chromium } = require("playwright");
const axe = fs.readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
const dist = path.resolve(process.argv[2]), pictures = process.argv[3];
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".webp": "image/webp", ".wasm": "application/wasm", ".ttf": "font/ttf", ".mp4": "video/mp4", ".jpg": "image/jpeg" };
// Under /grandmath/, as on GitHub Pages, so that an address from the root is found out.
const place = (address) => { const at = decodeURIComponent(address).replace(/^\/grandmath/, ""); return path.join(dist, at.endsWith("/") ? `${at}index.html` : at); };
const server = http.createServer((request, response) => {
  const address = new URL(request.url, "http://x").pathname;
  if (!address.startsWith("/grandmath/") || !fs.existsSync(place(address))) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(place(address))] ?? "application/octet-stream" }).end(fs.readFileSync(place(address)));
}).listen(0, "127.0.0.1");
await new Promise((done) => server.once("listening", done));
const home = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
const problems = [];
const pages = ["/grandmath/", ...fs.readdirSync(path.join(dist, "docs")).map((name) => `/grandmath/docs/${name}`)];
for (const [name, width, height] of [["wide", 1440, 900], ["narrow", 320, 700]]) {
  const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
  for (const address of pages) {
    const page = await context.newPage();
    const report = (text) => problems.push(`${address} (${name}): ${text}`);
    page.on("console", (message) => message.type() === "error" && report(message.text()));
    page.on("pageerror", (error) => report(error.message));
    page.on("request", (request) => request.url().startsWith(home) || report(`asks another server: ${request.url()}`));
    page.on("response", (response) => response.status() >= 400 && report(`${response.status()} ${response.url()}`));
    await page.goto(home + address, { waitUntil: "load" });
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (wide > 0) report(`scrolls sideways by ${wide}`);
    if (name === "wide") for (const link of await page.$$eval("a[href],img[src],source[src]", (found) => found.map((element) => element.href || element.src))) {
      const url = new URL(link);
      if (url.origin !== home) continue;
      if (!fs.existsSync(place(url.pathname))) report(`leads nowhere: ${url.pathname}`);
      else if (url.hash && url.pathname.includes("/docs/") && !fs.readFileSync(place(url.pathname), "utf8").includes(`id="${decodeURIComponent(url.hash.slice(1))}"`)) report(`no such heading: ${link}`);
    }
    await page.evaluate(axe);
    for (const found of (await page.evaluate(() => axe.run())).violations) report(`${found.id}: ${found.nodes[0].html.slice(0, 160)}`);
    if (pictures && (pages.indexOf(address) < 1 || address.endsWith("ai-settings.html"))) {
      await page.evaluate(async () => { for (const image of document.images) { image.loading = "eager"; await image.decode().catch(() => 0); } });
      fs.mkdirSync(pictures, { recursive: true });
      await page.screenshot({ path: path.join(pictures, `${address.split("/").pop() || "home"}-${name}.png`), fullPage: true });
    }
    await page.close();
  }
}
// The clock answers to its dials, and moves by itself only where movement is welcome.
const page = await browser.newPage();
await page.goto(`${home}/grandmath/`);
const first = await page.inputValue("#factor");
await page.waitForFunction((before) => document.querySelector("#factor").value !== before, first, { timeout: 8000 }).catch(() => problems.push("the clock does not move"));
await page.fill("#hours", "12"); await page.fill("#factor", "5");
if (!(await page.textContent("#says")).startsWith("5 and 12 share no divisor except 1")) problems.push("the clock does not answer to its dials");
await page.goto(`${home}/grandmath/studio/#clock`); await page.waitForSelector(".gm-timeline input", { timeout: 15000 }).catch(() => problems.push("Studio does not open a lesson"));
await browser.close(); server.close();
for (const problem of problems) console.error(problem);
console.log(problems.length ? `${problems.length} problems` : `ok: ${pages.length} pages, wide and narrow`);
process.exit(problems.length ? 1 : 0);
