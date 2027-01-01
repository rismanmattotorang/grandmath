// The page that the IDE shows: a scene and "play" that come in one breath are both heard.
// usage: node hosted.e2e.mjs <dist>    Needs Playwright.
import { readFile } from "node:fs/promises";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";

const { chromium } = createRequire(import.meta.url)("playwright");
const dist = path.resolve(process.argv[2] ?? "dist");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const server = http.createServer(async (request, response) => {
  const file = path.join(dist, path.normalize(new URL(request.url, "http://x").pathname));
  try {
    response.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" }).end(await readFile(file));
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const scene = JSON.parse(await readFile(new URL("../../../spec/examples/euclid-gcd.scene.json", import.meta.url)));
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.addInitScript((given) => {
    window.heard = [];
    window.ipc = {
      postMessage: (text) => {
        const message = JSON.parse(text);
        window.heard.push(message);
        // A host answers a little later, and then with everything at once.
        if (message.type === "ready")
          setTimeout(() => {
            window.grandmath.receive({ type: "load", scene: given });
            window.grandmath.receive({ type: "play" });
          });
      },
    };
  }, scene);
  await page.goto(`http://127.0.0.1:${server.address().port}/stage.html`);
  await page.waitForFunction(() => window.heard.some((message) => message.type === "tick" && message.tick > 0), undefined, { timeout: 8000 });
  console.log("ok: the scene plays when the host says so right after loading it");
} finally {
  await browser.close();
  server.close();
}
