# Studio

Studio shows the same lessons in a browser. It is also a place to draw a scene by hand.

![Studio's list of lessons](images/studio.webp)

On the website, choose **Try it**. From source, run `npm run build` and open `apps/studio/dist` with any web server, for example `npx serve apps/studio/dist`.

## Lessons

Play, pause, step and drag as in the desktop app. Sliders, questions, hints and reviews work too. Lean does not run in a browser, so proofs are checked in the desktop app.

![A lesson in Studio, in dark](images/studio-dark.webp)

The browser keeps your record on this device.

## Draw a scene

**Open a scene** takes a scene file (`.scene.json`), and **Edit** opens the one you see.

1. Add a rectangle, a circle, text or a formula, and drag it into place.
2. Go to a moment on the timeline.
3. Change a value and choose the mark beside it to keep the value at this moment. Between two kept values the scene moves.
4. Add steps with a title and a sentence. The learner can go from step to step.
5. **Play it**, or **Save** to get a file.

A scene is one file of plain JSON with whole numbers. The same file plays in the desktop app, in Studio and in a React page. The [specification](../../SPECS.md#5-scene-format-version-1) describes it in full.

## In your own React page

```tsx
import { Stage } from "@grandmath/stage";

<Stage scene={scene} />
```
