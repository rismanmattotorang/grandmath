import katex from "katex";
import type { Measure } from "./frame.ts";

/** A formula as HTML. TeX is rendered with trust off (`GM-SCENE-6`). */
export function formulaHtml(tex: string, displayMode = true): { html: string } | { fault: string } {
  try {
    return { html: katex.renderToString(tex, { displayMode, output: "html", trust: false, strict: "ignore", maxExpand: 1000 }) };
  } catch (error) {
    return { fault: error instanceof Error ? error.message : "it cannot be read" };
  }
}

/** Splits at dollar signs, as the desktop app does. One that has no partner is a dollar. */
export function proseParts(text: string): readonly ({ words: string } | { tex: string })[] {
  const parts: ({ words: string } | { tex: string })[] = [];
  let rest = text;
  for (;;) {
    const start = rest.indexOf("$");
    const end = start < 0 ? -1 : rest.indexOf("$", start + 1);
    if (end <= start + 1) break;
    parts.push({ words: rest.slice(0, start) }, { tex: rest.slice(start + 1, end) });
    rest = rest.slice(end + 1);
  }
  return [...parts, { words: rest }];
}

const EM = 100;
const sizes = new Map<string, { width: number; height: number }>();

/** Formula sizes come from the browser, which lays the formula out once. */
export const measureFormula: Measure = (tex) => {
  const known = sizes.get(tex);
  if (known) return known;
  const made = formulaHtml(tex);
  const box = document.createElement("div");
  box.className = "gm-math";
  Object.assign(box.style, { position: "absolute", visibility: "hidden", fontSize: `${EM}px` });
  if ("html" in made) box.innerHTML = made.html;
  document.body.append(box);
  const { width, height } = box.getBoundingClientRect();
  box.remove();
  const size = { width: width / EM, height: height / EM };
  sizes.set(tex, size);
  return size;
};

/** Widths change when KaTeX's own fonts arrive. */
export async function formulaFontsReady(): Promise<void> {
  await Promise.all(["KaTeX_Main", "KaTeX_Math", "KaTeX_Size1", "KaTeX_Size2", "KaTeX_AMS"].map((font) => document.fonts.load(`16px ${font}`)));
  sizes.clear();
}
