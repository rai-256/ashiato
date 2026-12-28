// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState } from "react";
import { jstMoment } from "./archives";
import { sourceLabel } from "./mediaStorage";
import { msg } from "./messages";
import { useScheme } from "./scheme";
import { font, SCHEMES, tone, TYPE } from "./tokens";

const m = msg("originalsCheck");

/** `GET /media/originals-check` の応答（crates/server の `originals_check.rs`）。 */
type OriginalsCheck = {
  last_completed_at: string | null;
  checked: number | null;
  place_unreadable_since: string | null;
  mismatch_count: number;
  mismatches: { problem: string; logical_source: string; captured_at: string; hidden: boolean; paths: string[] }[];
};

function isOriginalsCheck(v: unknown): v is OriginalsCheck {
  if (typeof v !== "object" || v === null) return false;
  const b = v as Partial<OriginalsCheck>;
  return (
    "last_completed_at" in b &&
    "place_unreadable_since" in b &&
    typeof b.mismatch_count === "number" &&
    Array.isArray(b.mismatches)
  );
}

function Result({ check }: { check: OriginalsCheck }): React.ReactElement {
  const more = check.mismatch_count - check.mismatches.length;
  return (
    <>
      <p style={{ margin: 0 }}>
        {check.last_completed_at === null ? m.never : m.last(jstMoment(check.last_completed_at), check.checked ?? 0)}
      </p>
      {check.place_unreadable_since !== null && (
        <p style={{ margin: 0 }}>{m.unreadable(jstMoment(check.place_unreadable_since))}</p>
      )}
      {check.mismatch_count > 0 && <p style={{ margin: 0 }}>{m.found(check.mismatch_count)}</p>}
      {check.mismatch_count === 0 && check.last_completed_at !== null && check.place_unreadable_since === null && (
        <p style={{ margin: 0 }}>{m.none}</p>
      )}
      {check.mismatches.map((x, i) => (
        <p key={i} data-testid="originals-check-item" style={{ margin: 0, overflowWrap: "anywhere" }}>
          {m.item(sourceLabel(x.logical_source), jstMoment(x.captured_at), x.paths, m.problem[x.problem] ?? x.problem, x.hidden)}
        </p>
      ))}
      {more > 0 && check.mismatches.length > 0 && <p style={{ margin: 0 }}>{m.more(more)}</p>}
    </>
  );
}

/** 稼働状況の「原本の確かめ」の欄（#611）。ほかの欄と別々に読み込む。 */
export function OriginalsCheckPanel({ userId }: { userId: string }): React.ReactElement {
  const c = SCHEMES[useScheme()];
  const [check, setCheck] = useState<OriginalsCheck | "loading" | "failed">("loading");
  useEffect(() => {
    let alive = true;
    fetch(`/api/media/originals-check?user_id=${userId}`)
      .then(async (res) => {
        const body: unknown = res.ok ? await res.json() : null;
        if (alive) setCheck(isOriginalsCheck(body) ? body : "failed");
      })
      .catch(() => {
        if (alive) setCheck("failed");
      });
    return () => {
      alive = false;
    };
  }, [userId]);
  return (
    <section
      data-testid="originals-check"
      style={{
        font: font(TYPE.body, 400, 1.6),
        color: tone(c.text),
        borderStyle: "solid",
        borderWidth: 1,
        borderColor: tone(c.muted),
        padding: 8,
        marginBottom: 12,
      }}
    >
      <strong style={{ display: "block" }}>{m.title}</strong>
      <p style={{ margin: 0 }}>{m.explain}</p>
      {check === "loading" && <p style={{ margin: 0 }}>{m.loading}</p>}
      {check === "failed" && <p style={{ margin: 0 }}>{m.failed}</p>}
      {typeof check === "object" && <Result check={check} />}
    </section>
  );
}
