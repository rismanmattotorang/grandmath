import type { Parameter } from "./messages.ts";

/** One slider for each thing that the learner can change. */
export function Parameters({ parameters, onChange }: { parameters: readonly Parameter[]; onChange: (id: string, value: number) => void }) {
  if (parameters.length === 0) return null;
  return (
    <div className="gm-parameters">
      {parameters.map((parameter) => (
        <label key={parameter.id}>
          <span>{parameter.label}</span>
          <input
            type="range"
            min={parameter.min}
            max={parameter.max}
            step={parameter.step}
            value={parameter.value}
            aria-valuetext={parameter.text}
            onChange={(event) => onChange(parameter.id, Number(event.target.value))}
          />
          <output>{parameter.text}</output>
        </label>
      ))}
    </div>
  );
}
