// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useRef, useState } from "react";
import { msg } from "./messages";
import {
  activeKinds,
  daysBetween,
  fromInput,
  isLong,
  kindNames,
  momentText,
  PAUSE_KINDS,
  sendPauseOp,
  spanText,
  toInput,
  usePauses,
  type OpenPause,
  type PauseKind,
  type PauseOp,
} from "./pauses";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { controlStyle, destructiveStyle, inputStyle, primaryStyle, sectionStyle } from "./surface";
import { font, MIN_TARGET_PX, SPACE, TYPE, tone, type SchemeColors } from "./tokens";

const m = msg("pause");
const common = msg("common");
const HOUR_MS = 3_600_000;
/** 「今から」の長さの選択肢（時間）。ほかの長さは「日時を選ぶ」で指定する。 */
const LENGTHS = [1, 3, 8, 24] as const;
/** 選んだ始まりが過ぎていても「今から」とみなす幅（サーバの `START_GRACE` と同じ） */
const START_GRACE_MS = 60_000;

/** 収集を止める・延ばす・再開する（issue #612）。設定の先頭に置く。 */
export function PausePanel({ colors: c }: { colors: SchemeColors }): React.ReactElement {
  // 日時の欄の印などブラウザの部品も、画面の明暗に合わせる
  const scheme = useScheme();
  const { open, failed, reload } = usePauses();
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  /** 応答も一覧も読めず、届いたか分からないままの「止める」。押し直しでは同じ番号で送る（停止を二重にしない） */
  const unanswered = useRef<{ key: string; pauseId: string; id: string; op: PauseOp } | null>(null);

  const send: Send = async (key, op, pauseId, done) => {
    if (busy) return false;
    setBusy(true);
    const again = unanswered.current?.key === key ? unanswered.current : null;
    // 押し直すまでに始まりが過ぎていたら「今から」に替える（番号と終わりは変えない。サーバは、省いた始まりを照合しない）
    if (again?.op.action === "start" && op.action === "start" && op.start_at === null) again.op = { ...again.op, start_at: null };
    const call = again ?? { key, pauseId: pauseId ?? crypto.randomUUID(), id: crypto.randomUUID(), op };
    const { error, answered } = await sendPauseOp(call.op, call.pauseId, call.id);
    const kinds = open?.find((p) => p.pause_id === call.pauseId)?.kinds ?? [];
    const now = await reload();
    unanswered.current = answered || now !== null ? null : call;
    // 「止める」は、応答ではなく読み直した一覧で決着させる（届いていたのに応答だけ失われた・押し直した時にはもう終わっていた）
    const made = now?.find((p) => p.pause_id === call.pauseId);
    let text = error ?? done;
    if (op.action === "start" && now !== null) {
      if (made !== undefined) text = startedText(made);
      else if (error === null) text = m.refused.already_ended ?? m.failed;
    }
    if (op.action === "resume" && error === null && now !== null) {
      const still = activeKinds(now).filter((k) => kinds.includes(k));
      if (still.length > 0) text = m.stillStopped(done, kindNames(still));
    }
    setNotice(text);
    setBusy(false);
    return error === null || made !== undefined;
  };

  return (
    <section data-testid="pause-section" aria-labelledby="pause-title" style={{ ...sectionStyle(c, c.surface1), colorScheme: scheme }}>
      <h2 id="pause-title" style={{ font: font(TYPE.body, 600), margin: "0 0 6px" }}>{m.title}</h2>
      <p style={{ margin: "0 0 4px" }}>{m.lead}</p>
      <ul style={{ margin: "0 0 8px", paddingLeft: 20, font: font(TYPE.caption), color: tone(c.text) }}>
        {m.notes.map((note) => <li key={note}>{note}</li>)}
      </ul>

      {failed && <p role="alert" data-testid="pause-failed">{m.loadFailed}</p>}
      {!failed && open === null && <p>{common.loading}</p>}
      {open !== null && open.length === 0 && <p data-testid="pause-none" style={{ margin: "0 0 8px" }}>{m.none}</p>}
      {open !== null && open.length > 0 && (
        <ul data-testid="pause-open" style={{ listStyle: "none", margin: "0 0 12px", padding: 0, display: "grid", gap: SPACE.targetGap }}>
          {open.map((p) => (
            // 終わりが変わったら入力の初めの値も変わるよう、終わりも鍵に入れる
            <OpenRow key={`${p.pause_id}-${p.end_at}`} pause={p} c={c} busy={busy} send={send} />
          ))}
        </ul>
      )}

      <StartForm c={c} busy={busy} send={send} say={setNotice} />
      <p role="status" data-testid="pause-notice" style={{ margin: "8px 0 0", minHeight: "1.4em" }}>{notice}</p>
    </section>
  );
}

/** 止めた後の知らせ。時刻はサーバが受けた値から出す。 */
function startedText(p: OpenPause): string {
  const end = momentText(p.end_at, true);
  return p.state === "active" ? m.started(kindNames(p.kinds), end) : m.reserved(kindNames(p.kinds), momentText(p.start_at), end);
}

/**
 * 7 日を超える停止を送る前の確かめ（年の打ち間違いで、何年も捨て続けない）。長さと残りの日数を見せ、別のボタンで進む。
 * 元のボタンは、二度押しでここを通り抜けないよう、出ている間は押せない。
 */
function LongConfirm({ c, busy, text, go, onGo, onBack }: {
  c: SchemeColors; busy: boolean; text: string; go: string; onGo: () => void; onBack: () => void;
}): React.ReactElement {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => box.current?.focus(), []);
  return (
    <div
      ref={box}
      role="group"
      tabIndex={-1}
      aria-label={text}
      data-testid="pause-long"
      {...{ [FOCUS_ATTR]: "" }}
      style={{ border: `1px solid ${tone(c.line)}`, borderRadius: 8, padding: 8, marginTop: 8, flexBasis: "100%" }}
    >
      <p style={{ margin: "0 0 8px", fontWeight: 600 }}>{text}</p>
      <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap }}>
        <button type="button" disabled={busy} {...{ [FOCUS_ATTR]: "" }} style={destructiveStyle(c)} onClick={onGo}>{go}</button>
        <button type="button" disabled={busy} {...{ [FOCUS_ATTR]: "" }} style={controlStyle(c)} onClick={onBack}>{m.longBack}</button>
      </div>
    </div>
  );
}

/** `key` は「同じ操作の押し直し」を見分ける。`pauseId` が `null` なら新しい停止 */
type Send = (key: string, op: PauseOp, pauseId: string | null, done: string) => Promise<boolean>;

function OpenRow({ pause, c, busy, send }: { pause: OpenPause; c: SchemeColors; busy: boolean; send: Send }): React.ReactElement {
  const [until, setUntil] = useState(() => toInput(new Date(Date.parse(pause.end_at) + HOUR_MS)));
  const end = fromInput(until);
  const active = pause.state === "active";
  const names = kindNames(pause.kinds);
  /** 確かめを出した時の入力。欄を変えたら確かめ直す */
  const [asked, setAsked] = useState<string | null>(null);
  const asking = end !== null && asked === until;
  const extend = (): void => {
    if (end === null) return;
    setAsked(null);
    void send(`extend ${pause.pause_id} ${until}`, { action: "extend", end_at: end.toISOString() }, pause.pause_id, m.extended(names, momentText(end.toISOString(), true)));
  };
  return (
    <li data-pause={pause.pause_id} data-state={pause.state} style={{ border: `1px solid ${tone(c.line)}`, borderRadius: 8, padding: 8 }}>
      <p style={{ margin: "0 0 4px", fontWeight: 600 }}>
        <span aria-hidden="true">{m.mark}</span>
        {active ? m.active(names) : m.scheduled(names)}
      </p>
      <p style={{ margin: "0 0 8px" }}>{spanText(pause)}</p>
      <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap, alignItems: "end" }}>
        <button
          type="button"
          disabled={busy}
          aria-label={active ? m.resumeOf(names) : m.cancelOf(names)}
          {...{ [FOCUS_ATTR]: "" }}
          style={primaryStyle(c)}
          onClick={() => void send(`resume ${pause.pause_id}`, { action: "resume" }, pause.pause_id, active ? m.resumed(names) : m.cancelled(names))}
        >
          {active ? m.resume : m.cancel}
        </button>
        <label style={{ display: "grid", gap: 2, font: font(TYPE.caption) }}>
          {m.extendTo}
          <input type="datetime-local" value={until} onChange={(e) => setUntil(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} />
        </label>
        <button
          type="button"
          disabled={busy || end === null || asking}
          aria-label={m.extendOf(names)}
          {...{ [FOCUS_ATTR]: "" }}
          style={destructiveStyle(c)}
          onClick={() => {
            // 今の終わりより後でない延長は、サーバが断る（確かめを挟まない）
            if (end !== null && end.getTime() > Date.parse(pause.end_at) && isLong(Date.parse(pause.start_at), end.getTime())) setAsked(until);
            else extend();
          }}
        >
          {m.extend}
        </button>
        {asking && (
          <LongConfirm
            c={c}
            busy={busy}
            text={m.longAsk(names, momentText(end.toISOString(), true), daysBetween(Date.parse(pause.start_at), end.getTime()), daysBetween(Date.now(), end.getTime()))}
            go={m.longExtend}
            onGo={extend}
            onBack={() => setAsked(null)}
          />
        )}
      </div>
    </li>
  );
}

function StartForm({ c, busy, send, say }: { c: SchemeColors; busy: boolean; send: Send; say: (text: string) => void }): React.ReactElement {
  const [kinds, setKinds] = useState<PauseKind[]>([]);
  const [mode, setMode] = useState<"now" | "range">("now");
  const [hours, setHours] = useState<number>(LENGTHS[0]);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");

  const start = fromInput(from);
  const end = fromInput(to);
  const reason =
    kinds.length === 0 ? m.chooseKind
    : mode === "range" && (start === null || end === null) ? m.chooseTimes
    : mode === "range" && start !== null && end !== null && end <= start ? m.endBeforeStart
    : null;

  /** 確かめを出した時の入力。種類か日時を変えたら確かめ直す */
  const [asked, setAsked] = useState<string | null>(null);
  const picked = `${kinds.join()} ${from} ${to}`;
  const asking = mode === "range" && reason === null && start !== null && end !== null && asked === picked;

  const submit = (e: React.FormEvent): void => {
    e.preventDefault();
    if (reason !== null || busy || asking) return;
    if (mode === "range" && start !== null && end !== null && isLong(start.getTime(), end.getTime())) {
      // 過ぎた始まりは、確かめても断られるだけなので先に言う
      if (start.getTime() < Date.now() - START_GRACE_MS) say(m.refused.past_start ?? m.failed);
      else setAsked(picked);
      return;
    }
    void stop(false);
  };

  const stop = async (confirmed: boolean): Promise<void> => {
    setAsked(null);
    // 確かめを読む間に選んだ始まりが過ぎたら「今から」で送る（過ぎた始まりとして断られないように）
    const now = mode === "now";
    const passed = confirmed && start !== null && start.getTime() <= Date.now();
    const endAt = now ? new Date(Date.now() + hours * HOUR_MS) : end;
    if (endAt === null) return;
    const ok = await send(
      `start ${kinds.join()} ${now ? hours : `${from} ${to}`}`,
      { action: "start", kinds, start_at: now || passed ? null : (start?.toISOString() ?? null), end_at: endAt.toISOString() },
      null,
      now ? m.started(kindNames(kinds), momentText(endAt.toISOString(), true)) : m.reserved(kindNames(kinds), momentText(start?.toISOString() ?? ""), momentText(endAt.toISOString(), true)),
    );
    if (ok) {
      setKinds([]);
      setFrom("");
      setTo("");
    }
  };

  const row: React.CSSProperties = { display: "inline-flex", alignItems: "center", gap: 6, minHeight: MIN_TARGET_PX, marginRight: 16 };
  const box: React.CSSProperties = { width: MIN_TARGET_PX, height: MIN_TARGET_PX, margin: 0, accentColor: tone(c.accentFill) };
  const field: React.CSSProperties = { border: "none", margin: "0 0 10px", padding: 0, minWidth: 0 };
  return (
    <form data-testid="pause-form" onSubmit={submit}>
      <fieldset style={field}>
        <legend style={{ font: font(TYPE.caption, 600), padding: 0, marginBottom: 4 }}>{m.what}</legend>
        <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap }}>
          {PAUSE_KINDS.map((kind) => (
            <label key={kind} style={row}>
              <input
                type="checkbox"
                checked={kinds.includes(kind)}
                onChange={(e) => setKinds(PAUSE_KINDS.filter((k) => (k === kind ? e.target.checked : kinds.includes(k))))}
                {...{ [FOCUS_ATTR]: "" }}
                style={box}
              />
              {m.kind[kind]}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset style={field}>
        <legend style={{ font: font(TYPE.caption, 600), padding: 0, marginBottom: 4 }}>{m.when}</legend>
        <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap, alignItems: "center" }}>
          <label style={row}>
            <input type="radio" name="pause-when" checked={mode === "now"} onChange={() => setMode("now")} {...{ [FOCUS_ATTR]: "" }} style={box} />
            {m.fromNow}
          </label>
          <label style={row}>
            <input type="radio" name="pause-when" checked={mode === "range"} onChange={() => setMode("range")} {...{ [FOCUS_ATTR]: "" }} style={box} />
            {m.pickTimes}
          </label>
        </div>
        {mode === "now" ? (
          <label style={{ display: "grid", gap: 2, font: font(TYPE.caption), maxWidth: "12em", marginTop: 6 }}>
            {m.length}
            <select value={hours} onChange={(e) => setHours(Number(e.target.value))} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)}>
              {LENGTHS.map((n) => <option key={n} value={n}>{m.hours(n)}</option>)}
            </select>
          </label>
        ) : (
          <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap, marginTop: 6 }}>
            <label style={{ display: "grid", gap: 2, font: font(TYPE.caption) }}>
              {m.from}
              <input type="datetime-local" value={from} onChange={(e) => setFrom(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} />
            </label>
            <label style={{ display: "grid", gap: 2, font: font(TYPE.caption) }}>
              {m.to}
              <input type="datetime-local" value={to} onChange={(e) => setTo(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} />
            </label>
          </div>
        )}
      </fieldset>
      <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap, alignItems: "center" }}>
        <button type="submit" disabled={busy || reason !== null || asking} {...{ [FOCUS_ATTR]: "" }} style={destructiveStyle(c)}>{m.stop}</button>
        <span aria-live="polite" data-testid="pause-reason" style={{ font: font(TYPE.caption) }}>{reason}</span>
        {asking && (
          <LongConfirm
            c={c}
            busy={busy}
            text={m.longAsk(kindNames(kinds), momentText(end.toISOString(), true), daysBetween(start.getTime(), end.getTime()), daysBetween(Date.now(), end.getTime()))}
            go={m.longStop}
            onGo={() => void stop(true)}
            onBack={() => setAsked(null)}
          />
        )}
      </div>
    </form>
  );
}
