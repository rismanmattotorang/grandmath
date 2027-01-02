// Makes the website: the front page, the guide from docs/guide, and Studio.
// usage: node site/build.mjs [out folder]   after `npm run build`
import fs from "node:fs";
import path from "node:path";
import { Marked } from "marked";

const root = path.resolve(import.meta.dirname, "..");
const out = path.resolve(process.argv[2] ?? path.join(import.meta.dirname, "dist"));
const SOURCE = "https://github.com/rismanmattotorang/grandmath";
const HOME = "https://rismanmattotorang.github.io/grandmath/";
const guide = ["README", "install", "learn", "lean", "graph", "assistant", "ai-settings", "studio", "rust", "keys", "command-line", "help"];
const read = (...parts) => fs.readFileSync(path.join(root, ...parts), "utf8");
const copy = (from, to) => fs.cpSync(path.join(root, from), path.join(out, to), { recursive: true });
const escape = (text) => text.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const slug = (text) => text.toLowerCase().replace(/<[^>]+>/g, "").replace(/[^\p{L}\p{N} -]/gu, "").replaceAll(" ", "-");
const target = (name) => (name === "README" ? "index.html" : `${name}.html`);

function page({ title, about, body, up = "", here = "", address }) {
  const link = (to, text, kind = "") => `<a href="${up}${to}"${kind}${here === to ? ' aria-current="page"' : ""}>${text}</a>`;
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${escape(title)}</title><meta name="description" content="${escape(about)}">
<link rel="canonical" href="${HOME}${address}"><link rel="icon" href="${up}mark.svg" type="image/svg+xml"><link rel="stylesheet" href="${up}style.css">
<meta property="og:title" content="${escape(title)}"><meta property="og:description" content="${escape(about)}"><meta property="og:type" content="website"><meta property="og:url" content="${HOME}${address}"><meta property="og:image" content="${HOME}images/social.png"><meta name="twitter:card" content="summary_large_image"><meta name="theme-color" content="#0e3b34"></head>
<body><a class="skip" href="#main">Skip to the content</a>
<header class="top"><div class="in"><a class="brand" href="${up || "./"}"><img src="${up}mark-reversed.svg" alt="">GrandMath</a>
<nav aria-label="Main">${link("docs/", "Guide")}${link("paper/grandmath.pdf", "Paper", ' class="wide"')}<a href="${SOURCE}">GitHub</a></nav><a class="button main" href="${up}studio/">Try it</a></div></header>
<main id="main">${body}</main>
<footer><div class="in"><div><b>GrandMath</b>Made by the Gaussian AI R&amp;D Team at <a href="https://gaussian.id">Gaussian.id</a>. Built on Zed and Lean, with an engine and graph code from <a href="https://github.com/rismanmattotorang/nafsaql">Nafs-Aql</a>. Independent of those projects and not endorsed by them.</div>
<ul><li><b>Use</b></li><li>${link("docs/install.html", "Install")}</li><li>${link("docs/", "Guide")}</li><li>${link("studio/", "Studio")}</li></ul>
<ul><li><b>Look inside</b></li><li><a href="${SOURCE}">Source code</a></li><li>${link("paper/grandmath.pdf", "Technical paper")}</li><li><a href="${SOURCE}/blob/main/LICENSING.md">Licences</a></li></ul></div></footer>
</body></html>
`;
}

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, "docs"), { recursive: true });
for (const [from, to] of [["site/src/style.css", "style.css"], ["site/src/clock.js", "clock.js"], ["brand/logo/mark.svg", "mark.svg"], ["brand/logo/mark-reversed.svg", "mark-reversed.svg"],
  ["assets/film/grandmath.mp4", "film/grandmath.mp4"], ["assets/film/poster.jpg", "film/poster.jpg"], ["docs/guide/images", "images"], ["site/images", "images"], ["assets/readme/social-preview.png", "images/social.png"],
  ["apps/studio/dist", "studio"], ["paper/grandmath.pdf", "paper/grandmath.pdf"], ...["Regular", "Medium", "SemiBold"].map((weight) => [`brand/fonts/Lexend-${weight}.ttf`, `fonts/Lexend-${weight}.ttf`]), ["brand/fonts/OFL.txt", "fonts/OFL.txt"]]) copy(from, to);
fs.writeFileSync(path.join(out, ".nojekyll"), "");

fs.writeFileSync(path.join(out, "index.html"), page({ title: "GrandMath: relearn mathematics by watching it move", address: "",
  about: "An open-source editor that animates Lean definitions, with learning paths and an AI tutor that runs on your own computer.", body: read("site/src/home.html") }));

const titles = guide.map((name) => read("docs/guide", `${name}.md`).match(/^# (.+)/)[1]);
guide.forEach((name, at) => {
  const source = read("docs/guide", `${name}.md`);
  let tables = 0;
  const marked = new Marked({ renderer: {
    heading({ tokens, depth, text }) { return `<h${depth} id="${slug(text)}">${this.parser.parseInline(tokens)}</h${depth}>\n`; },
    link({ href, tokens }) {
      const text = this.parser.parseInline(tokens);
      if (href.startsWith("../../")) return `<a href="${SOURCE}/blob/main/${href.slice(6)}">${text}</a>`;
      return `<a href="${escape(href.replace(/^([\w-]+)\.md/, (_, other) => target(other)))}">${text}</a>`;
    },
    image({ href, text }) {
      const file = fs.readFileSync(path.join(root, "docs/guide", href));
      const [width, height] = size(file);
      return `<img src="../${href}" alt="${escape(text)}" width="${width}" height="${height}" loading="lazy">`;
    },
  }, hooks: { postprocess: (html) => html.replaceAll("<table>", () => `<div class="scroll" tabindex="0" role="region" aria-label="Table ${++tables}"><table>`).replaceAll("</table>", "</table></div>").replaceAll("<pre>", '<pre tabindex="0">') } });
  const aside = guide.map((other, n) => `<a href="${target(other)}"${n === at ? ' aria-current="page"' : ""}>${n ? titles[n] : "Overview"}</a>`).join("");
  const turn = (n, word) => (titles[n] ? `<a href="${target(guide[n])}">${word}: ${n ? titles[n] : "Overview"}</a>` : "<span></span>");
  const about = source.split("\n").find((line) => /^[A-Z][^|]+\.$/.test(line)) ?? titles[at];
  fs.writeFileSync(path.join(out, "docs", target(name)), page({ up: "../", here: name === "README" ? "docs/" : `docs/${target(name)}`, address: `docs/${name === "README" ? "" : target(name)}`,
    title: at ? `${titles[at]} · GrandMath guide` : titles[at], about: about.replace(/[*`[\]]|\([^)]*\)/g, ""),
    body: `<div class="in docs"><aside><nav aria-label="Guide">${aside}</nav></aside><article>${marked.parse(source)}<div class="turns">${turn(at - 1, "Before")}${turn(at + 1, "Next")}</div></article></div>` }));
});
console.log(`${guide.length + 1} pages in ${path.relative(process.cwd(), out)}`);

/** Width and height of a lossy WebP picture, so that the page does not jump while it loads. */
function size(file) {
  if (file.toString("latin1", 12, 16) === "VP8X") return [1 + file.readUIntLE(24, 3), 1 + file.readUIntLE(27, 3)];
  return [file.readUInt16LE(26) & 0x3fff, file.readUInt16LE(28) & 0x3fff];
}
