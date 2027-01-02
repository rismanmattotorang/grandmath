// GrandMath's colours by role. The same values as `gm_native`'s `Palette`.
import { createContext, use } from "react";
import type { Role } from "./scene.ts";

type Colours = Record<Exclude<Role, "none">, string>;
export interface Palette {
  shapes: Colours;
  /** Letters are thin and need more contrast than shapes: 4.5 to 1 on paper (`GM-A11Y-3`). */
  letters: Colours;
}

const brand = { accent: "#FFB627", rust: "#D9542B", teal: "#2A8C82" };
const DAY = { ink: "#0E3B34", paper: "#F4F7F2" };
const NIGHT = { ink: "#F4F7F2", paper: "#0E3B34" };

export const LIGHT: Palette = {
  shapes: { ...DAY, ...brand, muted: "#5E7671" },
  letters: { ...DAY, accent: "#7A5300", rust: "#A33A15", teal: "#1A655D", muted: "#4A625C" },
};
export const DARK: Palette = {
  shapes: { ...NIGHT, ...brand, muted: "#A9BDB7" },
  letters: { ...NIGHT, accent: "#FFC95C", rust: "#FFA685", teal: "#8EDACF", muted: "#B3C6C0" },
};

export const PaletteContext = createContext<Palette>(LIGHT);

export function usePalette(): Palette {
  return use(PaletteContext);
}

export function shape(palette: Palette, role: Role | undefined): string {
  return role === undefined || role === "none" ? "none" : palette.shapes[role];
}

export function letter(palette: Palette, role: Role | undefined): string {
  const wanted = role ?? "ink";
  return wanted === "none" ? "transparent" : palette.letters[wanted];
}
