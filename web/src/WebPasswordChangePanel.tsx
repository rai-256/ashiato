// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useState } from "react";
import { dayLabel, momentLabel } from "./export";
import { msg } from "./messages";
import { listSatellites, revokeCredential } from "./satellites";
import { FOCUS_ATTR } from "./scheme";
import { inputStyle, primaryStyle, sectionStyle } from "./surface";
import { font, type SchemeColors, TYPE } from "./tokens";

const m = msg("secretChange");

/** 取り消していない衛星の資格情報 1 本（一覧の行）。 */
interface CredentialRow {
  satellite: string;
  satelliteName: string;
  id: string;
  label: string;
  issuedAt: string;
  lastUsedAt: string | null;
}

/** 変え終えた後の一覧の状態。`null` は出さない。 */
type CredentialList = { rows: CredentialRow[]; picked: string[]; left: boolean; loadFailed: boolean; busy: boolean };

const rowKey = (r: CredentialRow): string => `${r.satellite}/${r.id}`;

/** 取り消していない資格情報を、発行の新しい順に並べる（D12）。 */
async function loadRows(): Promise<CredentialRow[]> {
  const { satellites } = await listSatellites();
  return satellites
    .flatMap((s) => s.credentials.map((c) => ({ satellite: s.id, satelliteName: s.name, id: c.id, label: c.label, issuedAt: c.issued_at, lastUsedAt: c.last_used_at })))
    .sort((a, b) => Date.parse(b.issuedAt) - Date.parse(a.issuedAt));
}

export function WebPasswordChangePanel({ colors: c }: { colors: SchemeColors }): React.ReactElement {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [again, setAgain] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [creds, setCreds] = useState<CredentialList | null>(null);

  const revokePicked = async (): Promise<void> => {
    if (creds === null || creds.busy || creds.picked.length === 0) return;
    const targets = creds.rows.filter((r) => creds.picked.includes(rowKey(r)));
    setCreds({ ...creds, busy: true, left: false });
    const outcomes = await Promise.all(targets.map(async (r) => ({ r, out: await revokeCredential(r.satellite, r.id) })));
    const failed = outcomes.filter((o) => o.out.at !== "ok").map((o) => rowKey(o.r));
    const done = outcomes.filter((o) => o.out.at === "ok").map((o) => rowKey(o.r));
    setCreds((now) => now === null ? null : { ...now, rows: now.rows.filter((r) => !done.includes(rowKey(r))), picked: failed, left: failed.length > 0, busy: false });
  };
  const toggle = (key: string): void => setCreds((now) => now === null ? null : { ...now, picked: now.picked.includes(key) ? now.picked.filter((k) => k !== key) : [...now.picked, key] });

  const submit = async (event: React.FormEvent): Promise<void> => {
    event.preventDefault();
    if (busy) return;
    const values = { password: current, new_password: next, confirmation: again };
    setCurrent(""); setNext(""); setAgain(""); setMessage(null); setError(null); setCreds(null); setBusy(true);
    try {
      const response = await fetch("/api/web-password", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(values) });
      const body: unknown = await response.json().catch(() => null);
      if (response.status === 204) {
        setMessage(m.changedPassword);
        // 変え終えたら、衛星の資格情報の一覧を出す（落ちても変更の結果は消さない）
        try { setCreds({ rows: await loadRows(), picked: [], left: false, loadFailed: false, busy: false }); }
        catch { setCreds({ rows: [], picked: [], left: false, loadFailed: true, busy: false }); }
      } else setError(errorMessage(response.status, body));
    } catch { setError(m.failed); }
    finally { setBusy(false); }
  };

  return <section data-testid="web-password-change-section" aria-labelledby="web-password-change-title" style={sectionStyle(c, c.surface1)}>
    <h2 id="web-password-change-title" style={{ font: font(TYPE.body, 600), margin: "0 0 6px" }}>{m.webTitle}</h2>
    <form onSubmit={(event) => void submit(event)} style={{ display: "grid", gap: 6 }}>
      <label style={{ display: "grid", gap: 2 }}>{m.currentPassword}<input type="password" autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} /></label>
      <label style={{ display: "grid", gap: 2 }}>{m.newPassword}<input type="password" autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} /></label>
      <label style={{ display: "grid", gap: 2 }}>{m.newPasswordAgain}<input type="password" autoComplete="new-password" value={again} onChange={(e) => setAgain(e.target.value)} {...{ [FOCUS_ATTR]: "" }} style={inputStyle(c)} /></label>
      <button type="submit" disabled={busy} {...{ [FOCUS_ATTR]: "" }} style={primaryStyle(c)}>{m.change}</button>
    </form>
    {message !== null && <p role="status" style={{ margin: "8px 0 0" }}>{message}</p>}
    {error !== null && <p role="alert" style={{ margin: "8px 0 0" }}>{error}</p>}
    {creds !== null && <div data-testid="web-password-credentials" style={{ marginTop: 10 }}>
      <h3 style={{ font: font(TYPE.body, 600), margin: "0 0 4px" }}>{m.credentialsTitle}</h3>
      {creds.loadFailed && <p role="alert" style={{ margin: 0 }}>{m.credentialsLoadFailed}</p>}
      {!creds.loadFailed && creds.rows.length === 0 && <p data-testid="web-password-credentials-none" style={{ margin: 0 }}>{m.credentialsNone}</p>}
      {creds.rows.length > 0 && <>
        <p style={{ margin: "0 0 6px", font: font(TYPE.caption) }}>{m.credentialsLead}</p>
        <ul style={{ listStyle: "none", margin: 0, padding: 0, display: "grid", gap: 6 }}>
          {creds.rows.map((r) => <li key={rowKey(r)} data-testid="web-password-credential">
            <label style={{ display: "flex", gap: 8, alignItems: "flex-start" }}>
              <input type="checkbox" checked={creds.picked.includes(rowKey(r))} disabled={creds.busy} onChange={() => toggle(rowKey(r))} {...{ [FOCUS_ATTR]: "" }} />
              <span>
                <span style={{ display: "block" }}>{m.credentialRow(r.satelliteName, r.label)}</span>
                <span style={{ display: "block", font: font(TYPE.caption) }}>{m.credentialRowMeta(dayLabel(r.issuedAt), r.lastUsedAt === null ? null : momentLabel(r.lastUsedAt))}</span>
              </span>
            </label>
          </li>)}
        </ul>
        <button type="button" disabled={creds.busy || creds.picked.length === 0} onClick={() => void revokePicked()} {...{ [FOCUS_ATTR]: "" }} style={{ ...primaryStyle(c), marginTop: 8 }}>{m.credentialsRevoke}</button>
      </>}
      {creds.left && <p role="alert" style={{ margin: "8px 0 0" }}>{m.credentialsLeft}</p>}
    </div>}
  </section>;
}

function errorMessage(status: number, body: unknown): string {
  const error = typeof body === "object" && body !== null && typeof (body as { error?: unknown }).error === "string" ? (body as { error: string }).error : "";
  if (status === 403 && error === "wrong_password") return m.wrongPassword;
  if (status === 409 && error === "not_changeable") return m.notChangeable;
  if (status === 500 && error === "not_saved") return m.notSavedPassword;
  if (status === 429) return m.throttled;
  return ({ too_short: m.tooShort, placeholder: m.placeholder, same_as_api_token: m.sameAsApiToken, same_as_session_key: m.sameAsSessionKey, mismatch: m.mismatch } as Record<string, string>)[error] ?? m.failed;
}
