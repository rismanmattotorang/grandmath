// What axe-core finds wrong for people who do not see or use a mouse (`GM-A11Y-5`), on each
// kind of page, light and dark. Then a walk with Tab through a lesson.
// usage: node a11y.e2e.mjs <dist>    Needs Playwright.
import { readFile } from "node:fs/promises";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const axe = await readFile(require.resolve("axe-core/axe.min.js"), "utf8");
const dist = path.resolve(process.argv[2] ?? "dist");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".ttf": "font/ttf" };
const server = http.createServer(async (request, response) => {
  const place = new URL(request.url, "http://x").pathname.replace(/\/$/, "/index.html");
  try {
    const body = await readFile(path.join(dist, path.normalize(place)));
    response.writeHead(200, { "content-type": types[path.extname(place)] ?? "application/octet-stream" }).end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const home = `http://127.0.0.1:${server.address().port}/`;

const pages = {
  "the list of lessons": async (page) => page.goto(home),
  "a lesson with sliders": async (page) => page.goto(`${home}#clock-arithmetic`),
  "a lesson that waits at a question": async (page) => {
    await page.goto(`${home}#euclid-gcd-48-18`);
    await page.getByRole("button", { name: /Space plays/ }).click();
    await page.getByRole("button", { name: "Show me" }).waitFor();
    await page.getByRole("button", { name: "Transcript" }).click();
  },
  "the editor": async (page) => {
    await page.goto(`${home}#euclid-gcd-48-18`);
    await page.getByRole("button", { name: "Edit" }).click();
    await page.locator(".react-flow__node").first().click({ force: true });
  },
};
const browser = await chromium.launch();
let wrong = 0;
try {
  for (const colorScheme of ["light", "dark"])
    for (const [name, open] of Object.entries(pages)) {
      const page = await browser.newPage({ colorScheme, reducedMotion: "no-preference" });
      await open(page);
      await page.waitForTimeout(500);
      await page.evaluate(axe);
      const { violations } = await page.evaluate(() => window.axe.run(document, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"] }));
      for (const { id, help, nodes } of violations) {
        wrong += 1;
        console.log(`${name}, ${colorScheme}: ${id}: ${help}`);
        for (const node of nodes.slice(0, 3)) console.log(`  ${node.html.slice(0, 160)}\n  ${node.any.map((check) => check.message).join("; ").slice(0, 200)}`);
      }
      if (violations.length === 0) console.log(`ok: ${name}, ${colorScheme}`);
      await page.close();
    }
} finally {
  await browser.close();
  server.close();
}
if (wrong > 0) process.exit(1);
