// The Rust core in the browser: lessons for the learner's numbers, paths and reviews. What
// comes back is checked like any other message (`GM-WEB-1`).
import { PARAMETER, type Parameter, readScene, type Scene } from "@grandmath/stage";
import { z } from "zod";
import init, { answer, lesson, lessons, paths, plan } from "./wasm/gm_wasm.js";

const TOPIC = z.object({
  id: z.string(),
  lesson: z.string(),
  needs: z.array(z.string()),
  idea: z.string(),
  change: z.string(),
  ask: z.string(),
  answer: z.string(),
  formal: z.string(),
  file: z.string(),
  solution: z.string(),
  hints: z.array(z.string()),
});
const PATH = z.object({ id: z.string(), title: z.string(), summary: z.string(), library: z.string().optional(), topic: z.array(TOPIC) });
const LESSON = z.object({ id: z.string(), title: z.string(), summary: z.string(), sliders: z.number(), duration: z.number() });
const PLAN = z.object({ due: z.array(z.string()), learned: z.array(z.string()), next: z.record(z.string(), z.string().nullable()) });
const SHOWN = z.object({ scene: z.unknown(), parameters: z.array(PARAMETER) });

export type Topic = z.infer<typeof TOPIC>;
export type Path = z.infer<typeof PATH>;
export type LessonCard = z.infer<typeof LESSON>;
export type Plan = z.infer<typeof PLAN>;
export type Grade = "again" | "hard" | "good";

export interface Core {
  paths: Path[];
  lessons: Map<string, LessonCard>;
  show: (id: string, chosen: Readonly<Record<string, number>>) => { scene: Scene; parameters: Parameter[] };
  plan: (record: string) => Plan;
  answer: (record: string, topic: string, grade: Grade) => string;
}

/** Days since 1970 where the learner is. */
export function today(now = new Date()): number {
  return Math.floor((now.getTime() - now.getTimezoneOffset() * 60_000) / 86_400_000);
}

export async function loadCore(wasm?: BufferSource): Promise<Core> {
  await init(wasm ? { module_or_path: wasm } : undefined);
  const cards = z.array(LESSON).parse(JSON.parse(lessons()));
  return {
    paths: z.array(PATH).parse(JSON.parse(paths())),
    lessons: new Map(cards.map((card) => [card.id, card])),
    show: (id, chosen) => {
      const { scene, parameters } = SHOWN.parse(JSON.parse(lesson(id, JSON.stringify(chosen))));
      return { scene: readScene(scene), parameters };
    },
    plan: (record) => PLAN.parse(JSON.parse(plan(record, today()))),
    answer: (record, topic, grade) => answer(record, topic, today(), grade),
  };
}
