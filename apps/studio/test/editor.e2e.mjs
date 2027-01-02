// Makes a scene in the real editor: shapes, a drag, an arrow, motion, a step, undo, saving.
// usage: node apps/studio/test/editor.e2e.mjs <dist folder> [<folder for pictures>]
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const [dist, pictures] = process.argv.slice(2);
if (pictures) mkdirSync(pictures, { recursive: true });
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const server = http.createServer((request, reply) => {
  const file = path.join(dist, decodeURIComponent(request.url.split("?")[0]).replace(/\/$/, "/index.html"));
  readFile(file).then((body) => reply.writeHead(200, { "content-type": TYPES[path.extname(file)] ?? "application/octet-stream" }).end(body), () => reply.writeHead(404).end());
}).listen(0);
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
page.setDefaultTimeout(5000);
const faults = [];
page.on("pageerror", (error) => faults.push(error.message));
page.on("console", (message) => message.type() === "error" && faults.push(message.text()));
const picture = async (name) => pictures && page.screenshot({ path: path.join(pictures, `${name}.png`) });
const number = (title) => page.getByLabel(title, { exact: true }).inputValue().then(Number);
const middle = async (name) => {
  const box = await page.locator(`.react-flow__node[data-id="${name}"]`).boundingBox();
  return [box.x + box.width / 2, box.y + box.height / 2, box.x + box.width];
};
const ok = (what) => console.log(`ok: ${what}`);
try {
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.getByRole("button", { name: /Make a scene/ }).click();
  await page.getByRole("button", { name: "Rectangle" }).click();
  await page.getByRole("button", { name: "Circle" }).click();
  await page.getByRole("button", { name: "Formula" }).click();
  await page.waitForSelector('.react-flow__node[data-id="math-1"]');
  const drag = async (name, dx, dy) => {
    const [x, y] = await middle(name);
    await page.mouse.move(x, y); await page.mouse.down();
    // A hand starts slowly: a part moves only after the first pixel.
    await page.mouse.move(x + Math.sign(dx), y + Math.sign(dy) * 2);
    await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 4 }); await page.mouse.move(x + dx, y + dy, { steps: 4 }); await page.mouse.up();
    const [nextX, nextY] = await middle(name);
    assert.ok(Math.abs(nextX - x - dx) < 3 && Math.abs(nextY - y - dy) < 3, `${name} went to ${nextX - x}, ${nextY - y} and not ${dx}, ${dy}`);
  };
  await drag("math-1", 0, -160); await drag("rect-1", -220, 30); await drag("circle-1", 200, 30);
  ok("parts follow the mouse to where it lets go");
  const [, y, edge] = await middle("rect-1"); const [x2, y2] = await middle("circle-1");
  await page.mouse.move(edge, y); await page.mouse.down(); await page.mouse.move((edge + x2) / 2, y, { steps: 5 }); await page.mouse.move(x2, y2, { steps: 5 }); await page.mouse.up();
  assert.equal(await page.getByLabel("Part", { exact: true }).inputValue(), "arrow-1"); ok("a pull from one shape to another makes an arrow");
  await picture("drawn");
  await page.getByLabel("Part", { exact: true }).selectOption("circle-1");
  const start = await number("From the top");
  await page.getByRole("button", { name: /^From the top: keep/ }).click();
  await page.getByLabel("Moment", { exact: true }).fill("3000");
  await page.getByLabel("From the top", { exact: true }).fill(String(start - 100)); await page.keyboard.press("Enter");
  await page.getByLabel("Moment", { exact: true }).fill("1500");
  assert.ok(Math.abs((await number("From the top")) - (start - 50)) < 1); ok("a value at two moments becomes a motion");
  await page.getByLabel("Moment", { exact: true }).fill("3000");
  await page.getByRole("button", { name: "New step here" }).click();
  const title = page.getByRole("region", { name: "Steps" }).getByLabel("Title").first();
  await title.fill("It went up"); await title.blur();
  await page.getByRole("button", { name: "Undo" }).click(); assert.equal(await title.inputValue(), "New step");
  await page.getByRole("button", { name: "Redo" }).click(); assert.equal(await title.inputValue(), "It went up"); ok("undo and redo take a whole change");
  await title.fill(""); await title.blur();
  assert.match(await page.getByRole("status").innerText(), /cannot be empty/); assert.equal(await title.inputValue(), "It went up"); ok("what the format does not allow is refused with a reason");
  await page.locator('.react-flow__node[data-id="rect-1"]').focus(); await page.keyboard.press("Enter"); const left = await number("From the left");
  await page.keyboard.press("ArrowRight"); await page.waitForTimeout(100); assert.ok((await number("From the left")) > left); ok("the arrow keys move a part");
  const waiting = page.waitForEvent("download"); await page.getByRole("button", { name: "Save" }).click();
  const scene = JSON.parse(readFileSync(await (await waiting).path(), "utf8"));
  assert.deepEqual(scene.nodes.map((node) => node.id), ["rect-1", "circle-1", "math-1", "arrow-1"]);
  assert.equal(scene.source.status, "illustration"); assert.equal(scene.steps.length, 2); ok("the saved file is the scene");
  await page.getByRole("button", { name: "Play it" }).click(); await page.waitForSelector(".gm-stage"); ok("the stage plays it");
  await page.getByRole("button", { name: "Edit" }).click(); await page.waitForSelector('.react-flow__node[data-id="rect-1"]');
  await page.getByRole("button", { name: "Dark" }).click(); await page.waitForTimeout(300); await picture("dark");
  assert.deepEqual(faults, []);
} finally {
  await browser.close(); server.close();
}
