import { useMemo } from "react";
import { formulaHtml, proseParts } from "./formula.ts";

/** Words with formulas between dollar signs. */
export function Prose({ text }: { text: string }) {
  const parts = useMemo(() => proseParts(text).map((part) => ("tex" in part ? { ...part, made: formulaHtml(part.tex, false) } : part)), [text]);
  return parts.map((part, at) => {
    if (!("tex" in part)) return part.words;
    // KaTeX escapes the text that it is given, and trust is off.
    return "html" in part.made ? <span key={at} dangerouslySetInnerHTML={{ __html: part.made.html }} /> : `$${part.tex}$`;
  });
}
