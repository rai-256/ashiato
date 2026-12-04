// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useState } from "react";
import { arrangeKinds, foreignFieldKinds, type Kind } from "./kinds";
import { msg } from "./messages";
import {
  approveKind,
  dismissKind,
  notifyApprovalsChanged,
  reasonOf,
  unapproveKind,
  type Direction,
  type KindState,
  type Outcome,
  type Satellite,
} from "./satellites";
import { FOCUS_ATTR } from "./scheme";
import { controlStyle, destructiveStyle, inputStyle, primaryStyle } from "./surface";
import { DESTRUCTIVE_TARGET_PX, font, SPACE, TYPE, tone, type SchemeColors } from "./tokens";

const m = msg("satellites").approvals;
const ring = { [FOCUS_ATTR]: "" };
const wrap = { wordBreak: "break-all", overflowWrap: "anywhere" } as const;

const directionLabel = (d: Direction): string => (d === "read" ? m.read : m.write);

interface Props {
  satellite: Satellite;
  registry: Kind[] | null;
  colors: SchemeColors;
  /** ほかの操作が走っている間は押せない。 */
  busy: boolean;
  /** 承認・見送る・取り消しを送っている間は true。親は同じ小節のほかの操作（発行・外すなど）を止める（R23）。 */
  onWorking: (working: boolean) => void;
  /** 承認・見送る・取り消しが通った後に、一覧を読み直す。 */
  onChanged: () => Promise<void>;
}

/**
 * 衛星の小節の「承認」の欄（ST38 / design D9）。宣言された種類だけを、読む・書くの切り替えで並べる。
 *
 * **入れたパスワードは state にだけ持つ**。確認を閉じるか通れば捨てる。畳んでも描画を外さない親の中にあるので、
 * 確認と入れかけた値は畳んでも残る（D22）。
 */
export function SatelliteApprovals({ satellite: sat, registry, colors: c, busy, onWorking, onChanged }: Props): React.ReactElement {
  const [confirm, setConfirm] = useState<{ kind: string; direction: Direction } | null>(null);
  const [password, setPassword] = useState("");
  const [reason, setReason] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());

  const reg = registry ?? [];
  const nameOf = (kind: string): string => reg.find((k) => k.name === kind)?.display_name ?? kind;
  const groups = arrangeKinds(sat.kinds, reg);
  const pending = groups.reduce((n, g) => n + g.pending, 0);
  const off = busy || working;

  // 送っている間は自分と親の両方の操作を止める（R23）
  const work = (on: boolean): void => {
    setWorking(on);
    onWorking(on);
  };

  const closeConfirm = (): void => {
    setConfirm(null);
    setPassword("");
    setReason(null);
  };

  const finish = async <T,>(out: Outcome<T>): Promise<boolean> => {
    if (out.at !== "ok") {
      setReason(reasonOf(out, "other"));
      return false;
    }
    await onChanged();
    notifyApprovalsChanged();
    return true;
  };

  const toggle = async (row: KindState): Promise<void> => {
    if (row.state !== "approved") {
      setPassword("");
      setReason(null);
      setConfirm({ kind: row.kind, direction: row.direction });
      return;
    }
    closeConfirm();
    work(true);
    await finish(await unapproveKind(sat.id, row.kind, row.direction));
    work(false);
  };

  const dismiss = async (row: KindState): Promise<void> => {
    closeConfirm();
    work(true);
    await finish(await dismissKind(sat.id, row.kind, row.direction));
    work(false);
  };

  const approve = async (target: { kind: string; direction: Direction }): Promise<void> => {
    work(true);
    const out = await approveKind(sat.id, target.kind, target.direction, password);
    if (await finish(out)) closeConfirm();
    work(false);
  };

  const flip = (kind: string): void =>
    setOpened((prev) => {
      const next = new Set(prev);
      if (!next.delete(kind)) next.add(kind);
      return next;
    });

  const details = (kind: string): React.ReactElement | null => {
    const k = reg.find((x) => x.name === kind);
    if (k === undefined) return null;
    return (
      <div data-testid="approval-details" style={{ margin: "4px 0 6px", font: font(TYPE.caption), ...wrap }}>
        <p style={{ margin: "0 0 2px", font: font(TYPE.caption, 600) }}>{m.sources}</p>
        {k.sources.length === 0 ? (
          <p style={{ margin: "0 0 4px" }}>{m.noSources}</p>
        ) : (
          <ul style={{ margin: "0 0 4px", paddingLeft: 20 }}>
            {k.sources.map((s) => (
              <li key={s.logical_source}>{s.display_name}</li>
            ))}
          </ul>
        )}
        {k.fields.length > 0 && (
          <>
            <p style={{ margin: "0 0 2px", font: font(TYPE.caption, 600) }}>{m.fields}</p>
            <ul style={{ margin: "0 0 4px", paddingLeft: 20 }}>
              {k.fields.map((f) => (
                <li key={`${f.source}/${f.part}/${f.path}`}>{m.fieldLine(f.source, f.part, f.path)}</li>
              ))}
            </ul>
          </>
        )}
        {foreignFieldKinds(k, reg).map((other) => {
          const note = m.foreign[other];
          return note === undefined ? null : (
            <p key={other} style={{ margin: "0 0 2px" }}>
              {note}
            </p>
          );
        })}
      </div>
    );
  };

  return (
    <div data-testid="approvals" aria-label={m.title} role="group" style={{ marginTop: 8 }}>
      <h4 style={{ font: font(TYPE.body, 600), margin: "0 0 4px" }}>
        {m.title}
        {pending > 0 && (
          <span data-testid="approvals-pending" style={{ marginLeft: 8 }}>
            {m.pending(String(pending))}
          </span>
        )}
      </h4>
      <p data-testid="approvals-revoke-note" style={{ margin: "0 0 6px", font: font(TYPE.caption), ...wrap }}>
        {m.revokeNote}
      </p>

      {groups.length === 0 && (
        <p data-testid="approvals-empty" style={{ margin: "0 0 6px", font: font(TYPE.caption), ...wrap }}>
          {sat.declared ? m.noKinds : m.notDeclared}
        </p>
      )}

      {groups.map((g) => {
        const shown = opened.has(g.kind);
        return (
          <div key={g.kind} data-testid="approval-kind" data-kind={g.kind} style={{ margin: "0 0 6px", minWidth: 0 }}>
            <button
              type="button"
              aria-expanded={shown}
              {...ring}
              style={{ ...controlStyle(c), maxWidth: "100%", ...wrap, textAlign: "left" }}
              onClick={() => flip(g.kind)}
            >
              {nameOf(g.kind)}
            </button>
            {shown && details(g.kind)}
            {g.rows.map((row) => {
              const on = row.state === "approved";
              const dir = directionLabel(row.direction);
              const asking = confirm?.kind === row.kind && confirm.direction === row.direction;
              return (
                <div key={row.direction} data-testid="approval-row" data-direction={row.direction} data-state={row.state}>
                  <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: SPACE.targetGap, marginTop: 4 }}>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={on}
                      aria-label={m.toggle(nameOf(row.kind), dir)}
                      disabled={off}
                      {...ring}
                      style={on ? primaryStyle(c) : controlStyle(c)}
                      onClick={() => void toggle(row)}
                    >
                      {row.direction === "write" && row.origin !== null && m.origin[row.origin] !== undefined
                        ? m.writeWith(m.origin[row.origin]!)
                        : dir}
                    </button>
                    <span data-testid="approval-state" style={{ font: font(TYPE.caption), color: tone(c.muted) }}>
                      {m.state[row.state]}
                    </span>
                    {row.state === "pending" && (
                      <button type="button" disabled={off} {...ring} style={controlStyle(c)} onClick={() => void dismiss(row)}>
                        {m.dismiss}
                      </button>
                    )}
                  </div>
                  {asking && (
                    <form
                      data-testid="approval-confirm"
                      aria-label={m.confirmHeading(nameOf(row.kind), dir)}
                      style={{ display: "grid", gap: 6, margin: "6px 0" }}
                      onSubmit={(e) => {
                        e.preventDefault();
                        if (!off) void approve({ kind: row.kind, direction: row.direction });
                      }}
                    >
                      <p style={{ margin: 0, font: font(TYPE.body, 600), ...wrap }}>{m.confirmHeading(nameOf(row.kind), dir)}</p>
                      <p style={{ margin: 0, font: font(TYPE.caption), ...wrap }}>{m.revokeNote}</p>
                      <label style={{ display: "grid", gap: 2, minWidth: 0 }}>
                        {m.password}
                        <input
                          type="password"
                          autoFocus
                          autoComplete="off"
                          value={password}
                          onChange={(e) => setPassword(e.target.value)}
                          {...ring}
                          style={{ ...inputStyle(c), minHeight: DESTRUCTIVE_TARGET_PX, minWidth: 0 }}
                        />
                      </label>
                      {reason !== null && (
                        <p role="alert" data-testid="approval-reason" style={{ margin: 0, font: font(TYPE.caption), ...wrap }}>
                          {reason}
                        </p>
                      )}
                      <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap }}>
                        <button type="submit" disabled={off} {...ring} style={{ ...primaryStyle(c), minHeight: DESTRUCTIVE_TARGET_PX, minWidth: DESTRUCTIVE_TARGET_PX, padding: "8px 14px" }}>
                          {m.approve}
                        </button>
                        <button type="button" {...ring} style={destructiveStyle(c)} onClick={closeConfirm}>
                          {msg("common").cancel}
                        </button>
                      </div>
                    </form>
                  )}
                </div>
              );
            })}
          </div>
        );
      })}
      {confirm === null && reason !== null && (
        <p role="alert" data-testid="approval-reason" style={{ margin: "0 0 6px", font: font(TYPE.caption), ...wrap }}>
          {reason}
        </p>
      )}
    </div>
  );
}
