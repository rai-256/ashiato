// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState } from "react";
import { dateOnly, dateTime, driveLabel, needsPassword, type BackupDrive, type BackupSettings, type BackupStatus, type SaveKind } from "./backup";
import { msg } from "./messages";
import { RestoreTrial } from "./RestoreTrial";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { controlStyle, inputStyle, primaryStyle, sectionStyle } from "./surface";
import { font, SCHEMES, SPACE, TYPE } from "./tokens";

const m = msg("settings").backup;
const read = async <T,>(path: string): Promise<T> => {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`status_${response.status}`);
  return response.json() as Promise<T>;
};
const clone = (value: BackupSettings): BackupSettings => structuredClone(value);

export function BackupPanel(): React.ReactElement {
  const c = SCHEMES[useScheme()];
  const [settings, setSettings] = useState<BackupSettings | null>(null);
  const [draft, setDraft] = useState<BackupSettings | null>(null);
  const [status, setStatus] = useState<BackupStatus | null>(null);
  const [drives, setDrives] = useState<BackupDrive[]>([]);
  const [tab, setTab] = useState<SaveKind>("local");
  const [password, setPassword] = useState("");
  const [offsitePassword, setOffsitePassword] = useState("");
  const [askingPassword, setAskingPassword] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [loadError, setLoadError] = useState(false);
  const [busy, setBusy] = useState(false);

  const reload = async (): Promise<void> => {
    const [nextSettings, nextStatus, nextDrives] = await Promise.all([
      read<BackupSettings>("/api/backup/settings"),
      read<BackupStatus>("/api/backup-status"),
      read<BackupDrive[]>("/api/backup/drives"),
    ]);
    setSettings(nextSettings);
    setDraft(clone(nextSettings));
    setStatus(nextStatus);
    setDrives(nextDrives);
  };
  useEffect(() => { void reload().catch(() => setLoadError(true)); }, []);
  if (settings === null || draft === null || status === null) return <section data-testid="backup-section"><p>{loadError ? m.loadFailed : m.loading}</p>{loadError && <p role="status">{m.loadFailed}</p>}</section>;

  const local = draft.local;
  const offsite = draft.offsite;
  const localOff = !local.enabled;
  const offsiteOff = !offsite.enabled;
  const noKey = offsite.key_fingerprint === null;
  const localLabel = status.last_success === null ? m.localNever : `${m.localLast(dateTime(status.last_success.at), status.last_success.kind === "full" ? m.full : m.incremental)}${status.local.next_due === null ? "" : m.next(dateTime(status.local.next_due))}${status.local.taking !== null ? m.taking : ""}`;
  const offsiteLabel = noKey || offsite.url === null ? m.offsiteUnconfigured : status.offsite.last_sent === null ? m.offsiteNever : m.offsiteLast(dateOnly(status.offsite.last_sent.at), status.offsite.last_sent.kind === "full" ? m.full : m.incremental);
  // 状態の 2 行は保存した値から組む（保存していない入切の変更では変えない。spec: パスワードが違えば状態の 1 行目は入れているときの形のまま）
  const offSince = (value: string | null): string => value ? m.disabledSince(dateTime(value)) : m.disabled;
  const localLine = settings.local.enabled ? localLabel : offSince(settings.local.off_since);
  const offsiteLine = settings.offsite.key_fingerprint === null || settings.offsite.url === null ? m.offsiteUnconfigured : !settings.offsite.enabled ? offSince(settings.offsite.off_since) : !settings.local.enabled ? m.noSource : offsiteLabel;
  const updateLocal = (part: Partial<typeof local>): void => setDraft((old) => old === null ? old : { ...old, local: { ...old.local, ...part } });
  const updateOffsite = (part: Partial<typeof offsite>): void => setDraft((old) => old === null ? old : { ...old, offsite: { ...old.offsite, ...part } });
  const doSave = async (): Promise<void> => {
    if (busy) return;
    if ((needsPassword(tab, settings, draft) || (tab === "offsite" && offsitePassword !== "")) && !askingPassword) { setAskingPassword(true); return; }
    setBusy(true);
    const body = tab === "local"
      ? { enabled: local.enabled, frequency: local.frequency, hour: local.hour, full_weekday: local.full_weekday, encrypt: local.encrypt, place: local.place, ...(password ? { password } : {}) }
      : { enabled: offsite.enabled, url: offsite.url, ...(offsitePassword ? { password: offsitePassword } : {}), ...(password ? { login_password: password } : {}) };
    try {
      const response = await fetch(`/api/backup/settings/${tab}`, { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
      if (!response.ok) {
        const result = await response.json().catch(() => ({})) as { error?: string; reason?: string };
        setNotice(response.status === 429 ? m.waitAndRetry : result.error === "place_unusable" ? m.placeUnusable(result.reason ?? "") : result.error === "wrong_password" ? m.wrongPassword : result.error === "invalid_url" ? m.invalidUrl : result.error === "no_key" ? m.noKey : m.notSaved);
        // パスワードが違うときは入力を空にして聞いたままにする（spec: パスワードの入力は空になり）
        setPassword(""); setAskingPassword(result.error === "wrong_password"); setBusy(false); return;
      }
      setPassword(""); setOffsitePassword(""); setAskingPassword(false); setNotice(m.saved); setBusy(false); await reload();
    } catch { setNotice(m.notSaved); setPassword(""); setAskingPassword(false); setBusy(false); }
  };
  const actionError = async (response: Response): Promise<void> => {
    if (response.ok) return;
    const result = await response.json().catch(() => ({})) as { error?: string };
    setNotice(result.error === "busy" ? m.busy : result.error === "backup_off" ? m.disabled : result.error === "offsite_off" ? m.disabled : m.notSaved);
  };
  const takeNow = async (): Promise<void> => {
    if (busy) return;
    setBusy(true);
    try {
      await actionError(await fetch("/api/backup/take-now", { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" }));
      await reload();
    } catch { setNotice(m.notSaved); } finally { setBusy(false); }
  };
  const sendNow = async (): Promise<void> => {
    if (busy) return;
    setBusy(true);
    try {
      await actionError(await fetch("/api/backup/offsite/send-now", { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" }));
      await reload();
    } catch { setNotice(m.notSaved); } finally { setBusy(false); }
  };
  // 保存した置き場は一番上に、選んだ形で、その場所ごと出す（D13）。インストーラでフォルダまで選んだ場所
  // （E:\keep\ashiato-backups\sets）はドライブの行の place と合う。ドライブが一覧に無ければ場所だけの行を出す。
  // 並びは保存した値から決め、選んでいる印だけを下書きから付ける。下書きから並べると、選んだ瞬間に行が動いて矢印キーで
  // 届かない行が出て、保存した場所の行は別の行を選ぶと消えて戻せない（review/code.md R42）
  const savedPlace = settings.local.place;
  const placeOf = (drive: BackupDrive, place: string): boolean => place === drive.name || place === drive.place;
  const savedDrive = savedPlace === "default" ? undefined : drives.find((drive) => placeOf(drive, savedPlace));
  const savedFolder = savedPlace !== "default" && savedDrive === undefined ? savedPlace : null;
  const driveRow = (drive: BackupDrive) => <label key={drive.name} style={{ display: "block" }}><input type="radio" name="backup-place" value={drive.name} disabled={!drive.selectable} checked={placeOf(drive, local.place)} onChange={() => updateLocal({ place: drive === savedDrive ? savedPlace : drive.name })} />{driveLabel(drive)}{drive === savedDrive && savedPlace !== drive.name ? ` ${savedPlace}` : ""} {!drive.selectable && reason(drive)}</label>;
  const reason = (drive: BackupDrive): string => drive.reason === "no_permissions" ? m.driveFilesystem : drive.reason === "network" ? m.driveNetwork : drive.reason === "not_ready" ? m.driveUnreadable : drive.reason === "same_drive" ? m.sameDrive : "";

  return <section data-testid="backup-section" aria-labelledby="backup-title" style={sectionStyle(c, c.surface1)}>
    <h2 id="backup-title" style={{ font: font(TYPE.body, 600), margin: "0 0 6px" }}>{m.title}</h2>
    {settings.controls_unreadable === true && <p role="status" data-testid="backup-controls-unreadable">{m.controlsUnreadable}</p>}
    <p data-testid="backup-status-local" style={{ margin: "0 0 4px" }}>{m.statusLine(m.local, localLine)}</p>
    <p data-testid="backup-status-offsite" style={{ margin: "0 0 8px" }}>{m.statusLine(m.offsite, offsiteLine)}</p>
    <div role="tablist" aria-label={m.tabs} style={{ display: "flex", gap: SPACE.targetGap, marginBottom: 8 }}>
      <button role="tab" aria-selected={tab === "local"} onClick={() => setTab("local")} {...{ [FOCUS_ATTR]: "" }} style={tab === "local" ? primaryStyle(c) : controlStyle(c)}>{m.local}</button>
      <button role="tab" aria-selected={tab === "offsite"} onClick={() => setTab("offsite")} {...{ [FOCUS_ATTR]: "" }} style={tab === "offsite" ? primaryStyle(c) : controlStyle(c)}>{m.offsite}</button>
    </div>
    {(tab === "local" ? localOff : offsiteOff) && <p role="status" style={{ margin: "0 0 8px" }}>{offSince(tab === "local" ? local.off_since : offsite.off_since)}</p>}
    {tab === "local" ? <div data-testid="backup-local-controls">
      <label style={{ display: "block", marginBottom: 6 }}>{m.enabled}<input type="checkbox" aria-label={m.localEnabled} checked={local.enabled} onChange={(e) => updateLocal({ enabled: e.target.checked })} /></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.frequency}<select aria-label={m.frequency} value={local.frequency} onChange={(e) => updateLocal({ frequency: e.target.value as typeof local.frequency })} style={inputStyle(c)}><option value="daily">{m.daily}</option><option value="every_12h">{m.every12h}</option><option value="every_6h">{m.every6h}</option></select></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.hour}<input aria-label={m.hour} type="number" min="0" max="23" value={local.hour} onChange={(e) => updateLocal({ hour: Number(e.target.value) })} style={inputStyle(c)} /></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.weekday}<select aria-label={m.weekday} value={local.full_weekday} onChange={(e) => updateLocal({ full_weekday: e.target.value as typeof local.full_weekday })} style={inputStyle(c)}>{(["sun", "mon", "tue", "wed", "thu", "fri", "sat"] as const).map((day) => <option key={day} value={day}>{m.days[day]}</option>)}</select></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.encrypt}<input aria-label={m.encrypt} type="checkbox" checked={local.encrypt} disabled={noKey && !local.encrypt} onChange={(e) => updateLocal({ encrypt: e.target.checked })} /></label>
      {noKey && <p>{m.keyCommand}</p>}
      <fieldset style={{ border: 0, padding: 0, margin: "0 0 8px" }}><legend>{m.place}</legend>{savedDrive ? driveRow(savedDrive) : savedFolder !== null && <label style={{ display: "block" }}><input type="radio" name="backup-place" value={savedFolder} checked={local.place === savedFolder} onChange={() => updateLocal({ place: savedFolder })} />{savedFolder}</label>}<label style={{ display: "block" }}><input type="radio" name="backup-place" value="default" checked={local.place === "default"} onChange={() => updateLocal({ place: "default" })} />{m.defaultPlace}</label>{drives.filter((drive) => drive !== savedDrive).map(driveRow)}</fieldset>
      <button type="button" disabled={localOff || busy || status.local.now_pending} onClick={() => void takeNow()} {...{ [FOCUS_ATTR]: "" }} style={controlStyle(c)}>{m.takeNow}</button>
    </div> : <div data-testid="backup-offsite-controls">
      {noKey && <p>{m.keyCommand}</p>}
      <label style={{ display: "block", marginBottom: 6 }}>{m.enabled}<input type="checkbox" aria-label={m.offsiteEnabled} checked={offsite.enabled} onChange={(e) => updateOffsite({ enabled: e.target.checked })} /></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.url}<input aria-label={m.url} value={offsite.url ?? ""} onChange={(e) => updateOffsite({ url: e.target.value })} style={inputStyle(c)} /></label>
      <label style={{ display: "block", marginBottom: 6 }}>{m.restPassword}<input aria-label={m.restPassword} type="password" autoComplete="off" value={offsitePassword} onChange={(e) => setOffsitePassword(e.target.value)} style={inputStyle(c)} /></label>
      {offsite.password_set && <p>{m.passwordSaved}</p>}
      {offsite.key_fingerprint && <p>{m.keyFingerprint(offsite.key_fingerprint)}</p>}
      <button type="button" disabled={offsiteOff || noKey || localOff || busy || status.offsite.sending !== null} onClick={() => void sendNow()} {...{ [FOCUS_ATTR]: "" }} style={controlStyle(c)}>{m.sendNow}</button>
    </div>}
    {askingPassword && <div data-testid="backup-password-confirm"><p>{m.passwordRequired}</p><label>{m.loginPassword}<input aria-label={m.loginPassword} type="password" autoComplete="off" value={password} onChange={(e) => setPassword(e.target.value)} style={inputStyle(c)} /></label><div><button type="button" onClick={() => void doSave()} disabled={!password} style={primaryStyle(c)}>{m.save}</button><button type="button" onClick={() => { setPassword(""); setAskingPassword(false); }} style={controlStyle(c)}>{m.cancel}</button></div></div>}
    {!askingPassword && <button type="button" onClick={() => void doSave()} disabled={busy} {...{ [FOCUS_ATTR]: "" }} style={primaryStyle(c)}>{m.save}</button>}
    {settings.retained.map((copy, index) => copy.place !== "" ? <p key={`place-${index}`}>{m.retainedPlace(copy.place)}</p> : <p key={`repo-${index}`}>{m.retainedRepository(copy.repository)} <button type="button" style={controlStyle(c)} onClick={() => void (async () => { try { await actionError(await fetch(`/api/backup/leftovers/repos/${index}?repository=${encodeURIComponent(copy.repository)}`, { method: "DELETE" })); await reload(); } catch { setNotice(m.notSaved); } })()}>{m.cleanup}</button></p>)}
    {notice && <p role="status">{notice}</p>}
    {settings.offsite.url !== null && !noKey && status.restore_trial !== undefined && <RestoreTrial initial={status.restore_trial} />}
  </section>;
}
