// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState, type CSSProperties } from "react";
import { dateTime, dateWithYear, type BackupStatus, type RestoreTrialStatus } from "./backup";
import { msg } from "./messages";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { controlStyle, inputStyle } from "./surface";
import { SERVER_ALERTS_CHANGED } from "./serverAlerts";
import { SCHEMES } from "./tokens";

const m = msg("settings").restoreTrial;
const PATH = "/api/backup/offsite/restore-trial";
/** 走っている間に状態を読み直す間。 */
const POLL_MS = 3000;
const GB = 1_000_000_000;
/**
 * 鍵の字を伏せる。type="password" にしないのは、ブラウザの保管庫に「ログインのパスワード」として
 * 覚えさせないため（保管を勧める窓は autocomplete="off" では止まらない）。
 */
const HIDDEN = { WebkitTextSecurity: "disc" } as CSSProperties;

/** この頁で始めたか見かけた試しが、まだ終わっていない。ほかの頁へ移っている間に終わることがあるので、部品の外に持つ。 */
let unsettled = false;

/** 試しが終わっていたら、上の帯に読み直させる。 */
function settle(trial: RestoreTrialStatus): void {
  if (trial.running_since !== null) unsettled = true;
  else if (unsettled) {
    unsettled = false;
    window.dispatchEvent(new Event(SERVER_ALERTS_CHANGED));
  }
}

function stateText(trial: RestoreTrialStatus): string {
  if (trial.last_success !== null) {
    const { at, copy_taken_at, records } = trial.last_success;
    const next = trial.due ? m.dueNow : trial.next_due === null ? "" : m.next(dateWithYear(trial.next_due));
    return m.succeeded(dateWithYear(at), dateTime(copy_taken_at), records.toLocaleString("ja-JP")) + next;
  }
  if (!trial.ready) return m.noCopy;
  if (trial.last_failure !== null) return m.notYet;
  return trial.standing === "replaced" ? m.replaced : m.never;
}

function failureText(failure: NonNullable<RestoreTrialStatus["last_failure"]>): string {
  const space = failure.needed_bytes === null || failure.free_bytes === null ? "" : m.space(Math.ceil(failure.needed_bytes / GB), Math.floor(failure.free_bytes / GB));
  return m.failed(dateTime(failure.at), `${m.reasons[failure.reason] ?? m.reasons.failed}${space}`);
}

/** 戻せるかの試し（#610）。打った鍵は要求の本文だけに載せ、押した直後に画面の状態から消す。 */
export function RestoreTrial({ initial }: { initial: RestoreTrialStatus }): React.ReactElement {
  const c = SCHEMES[useScheme()];
  const [trial, setTrial] = useState(initial);
  const [key, setKey] = useState("");
  const [shown, setShown] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const running = trial.running_since !== null;

  const reload = async (): Promise<void> => {
    const response = await fetch("/api/backup-status");
    if (!response.ok) return;
    const next = (await response.json() as BackupStatus).restore_trial;
    if (next === undefined) return;
    setTrial(next);
    settle(next);
  };
  useEffect(() => settle(initial), [initial]);
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => void reload().catch(() => undefined), POLL_MS);
    return () => clearInterval(timer);
  }, [running]);

  const call = async (init: RequestInit): Promise<void> => {
    setSending(true);
    setNotice(null);
    try {
      const response = await fetch(PATH, init);
      if (!response.ok) {
        const { error } = await response.json().catch(() => ({})) as { error?: string };
        setNotice(m.errors[error ?? ""] ?? m.notStarted);
      } else unsettled = true;
      await reload();
    } catch { setNotice(m.notStarted); } finally { setSending(false); }
  };
  const start = (): void => {
    const body = JSON.stringify({ key });
    setKey("");
    setShown(false);
    void call({ method: "POST", headers: { "Content-Type": "application/json" }, body });
  };

  return <div data-testid="restore-trial" style={{ margin: "12px 0" }}>
    <p data-testid="restore-trial-state" style={{ margin: "0 0 4px" }}>{m.line(stateText(trial))}</p>
    {trial.last_failure !== null && !running && <p data-testid="restore-trial-failure" role="status" style={{ margin: "0 0 4px" }}>{failureText(trial.last_failure)}</p>}
    {running
      ? <p role="status" style={{ margin: "0 0 4px" }}>{m.running(dateTime(trial.running_since))} <button type="button" disabled={sending} onClick={() => void call({ method: "DELETE" })} {...{ [FOCUS_ATTR]: "" }} style={controlStyle(c)}>{m.cancel}</button></p>
      : trial.ready && <form autoComplete="off" onSubmit={(e) => { e.preventDefault(); if (key !== "" && !sending) start(); }}>
        <p style={{ margin: "0 0 6px" }}>{m.explain}</p>
        <label style={{ display: "block", marginBottom: 6 }}>{m.key}<input aria-label={m.key} type="text" value={key} onChange={(e) => setKey(e.target.value)} autoComplete="off" autoCorrect="off" autoCapitalize="characters" spellCheck={false} style={{ ...inputStyle(c), width: "100%", maxWidth: "28em", display: "block", ...(shown ? {} : HIDDEN) }} /></label>
        <label style={{ display: "inline-flex", alignItems: "center", minHeight: 24, marginBottom: 6 }}><input type="checkbox" checked={shown} onChange={(e) => setShown(e.target.checked)} />{m.show}</label>
        <div><button type="submit" disabled={key === "" || sending} {...{ [FOCUS_ATTR]: "" }} style={controlStyle(c)}>{m.start}</button></div>
      </form>}
    {notice !== null && <p role="status">{notice}</p>}
  </div>;
}
