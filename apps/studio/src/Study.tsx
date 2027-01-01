// What belongs to a topic besides its picture (`GM-LRN-2`): the idea, one thing to change, a
// question to answer first, the statement, and an exercise in Lean.
import { useState } from "react";
import type { Grade, Topic } from "./core.ts";

export function Study({ topic, needs, onGrade }: { topic: Topic; needs: { id: string; title: string }[]; onGrade: (grade: Grade) => void }) {
  const [shown, setShown] = useState(false);
  const [graded, setGraded] = useState<Grade>();
  const [hints, setHints] = useState(0);
  const [solved, setSolved] = useState(false);
  const [copied, setCopied] = useState(false);
  const grade = (value: Grade) => {
    setGraded(value);
    onGrade(value);
  };
  const copy = () =>
    void navigator.clipboard.writeText(topic.file).then(
      () => setCopied(true),
      () => setCopied(false),
    );
  return (
    <aside className="study" aria-label="About this topic">
      {needs.length > 0 && (
        <p className="quiet">
          Builds on{" "}
          {needs.map((need, at) => (
            <span key={need.id}>
              {at > 0 && ", "}
              <a href={`#${need.id}`}>{need.title}</a>
            </span>
          ))}
        </p>
      )}
      <section>
        <h3>The idea</h3>
        <p>{topic.idea}</p>
      </section>
      <section>
        <h3>Change something</h3>
        <p>{topic.change}</p>
      </section>
      <section className="ask">
        <h3>Answer first</h3>
        <p>{topic.ask}</p>
        {shown ? (
          <>
            <p role="status">{topic.answer}</p>
            {graded ? (
              <p className="quiet">{graded === "again" ? "It comes back tomorrow." : "Noted. It comes back when it is time."}</p>
            ) : (
              <div className="row">
                <span>Did you know it?</span>
                <button type="button" onClick={() => grade("again")}>
                  No
                </button>
                <button type="button" onClick={() => grade("hard")}>
                  Partly
                </button>
                <button type="button" onClick={() => grade("good")}>
                  Yes
                </button>
              </div>
            )}
          </>
        ) : (
          <button type="button" onClick={() => setShown(true)}>
            Show the answer
          </button>
        )}
      </section>
      <section>
        <h3>The statement</h3>
        <pre>{topic.formal}</pre>
      </section>
      <section>
        <h3>Prove it in Lean</h3>
        <p className="quiet">Replace sorry by a proof. GrandMath for the desktop opens this exercise in its editor and checks it with Lean.</p>
        <pre>{topic.file.trim()}</pre>
        {topic.hints.slice(0, hints).map((hint, at) => (
          <p key={hint}>
            <strong>Hint {at + 1}.</strong> {hint}
          </p>
        ))}
        {solved && <pre>{topic.solution.trim()}</pre>}
        <div className="row">
          <button type="button" onClick={copy}>
            {copied ? "Copied" : "Copy"}
          </button>
          {hints < topic.hints.length && (
            <button type="button" onClick={() => setHints(hints + 1)}>
              {hints === 0 ? "Hint" : "Next hint"}
            </button>
          )}
          {!solved && (
            <button type="button" onClick={() => setSolved(true)}>
              Show a solution
            </button>
          )}
        </div>
      </section>
    </aside>
  );
}
