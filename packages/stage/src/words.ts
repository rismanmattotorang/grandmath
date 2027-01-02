// Colours for source code in a picture, by the same rules as `gm_native`.
import words from "../../../spec/words.json";
import type { Role } from "./scene.ts";

export interface Piece {
  text: string;
  role: Role;
}

const LANGUAGES: Record<string, { words: ReadonlySet<string>; line: string; open: string; close: string } | undefined> = {
  lean: { words: new Set(words.lean), line: "--", open: "/-", close: "-/" },
  rust: { words: new Set(words.rust), line: "//", open: "/*", close: "*/" },
};
const LETTER = /^[\p{L}\p{N}_][\p{L}\p{N}_'!?]*/u;

/** The pieces of every line of `text`. Put together, the pieces of a line are the line. */
export function pieces(text: string, language: string): Piece[][] {
  const known = LANGUAGES[language];
  let comments = 0;
  return linesOf(text).map((line) => {
    const found: Piece[] = [];
    const add = (piece: string, role: Role) => {
      const last = found.at(-1);
      if (last?.role === role) last.text += piece;
      else found.push({ text: piece, role });
    };
    let rest = line;
    while (rest) {
      const [first = ""] = rest;
      let [piece, role]: [string, Role] = [first, known?.words.has(first) ? "rust" : "ink"];
      const word = LETTER.exec(rest)?.[0];
      if (known && comments > 0) {
        role = "muted";
        if (rest.startsWith(known.close)) [piece, comments] = [known.close, comments - 1];
        else if (rest.startsWith(known.open)) [piece, comments] = [known.open, comments + 1];
      } else if (known && rest.startsWith(known.open)) {
        [piece, role, comments] = [known.open, "muted", comments + 1];
      } else if (known && rest.startsWith(known.line)) {
        [piece, role] = [rest, "muted"];
      } else if (known && first === '"') {
        [piece, role] = [/^"(?:\\.|[^"\\])*"?/.exec(rest)?.[0] ?? rest, "teal"];
      } else if (word) {
        piece = word;
        if (known?.words.has(word)) role = "rust";
        else role = known && /^[\p{Lu}0-9]/u.test(word) ? "teal" : "ink";
      }
      add(piece, role);
      rest = rest.slice(piece.length);
    }
    return found;
  });
}

export function linesOf(text: string): string[] {
  const lines = text.split(/\r?\n/);
  if (lines.at(-1) === "") lines.pop();
  return lines;
}
