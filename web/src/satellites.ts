// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 衛星と資格情報の口（`/satellites` の 5 本。ST29 / design D11 / D12）の型と呼び手。
 *
 * **形が違えば失敗として出す**（`export.ts` と同じ形）。**資格情報の値は `issueCredential` の戻り値にだけ載る** ——
 * 保存領域・URL・ログには載せない（D6 / D12）。
 */

import { msg } from "./messages";

/** 400 / 403 / 409 の本文の種別（サーバの `SatelliteError`・`ApprovalError`・`ReassignError`）。画面が日本語の理由に引く。 */
export const REFUSAL_KINDS = [
  "malformed",
  "reserved",
  "body_prefix",
  "name_invalid",
  "identifier_taken",
  "name_taken",
  "builtin",
  "removed",
  // ST38: 承認・見送る・発行・種類の選び直しの断り（design D14）
  "wrong_password",
  "not_declared",
  "unclassified",
  "unknown_kind",
  "not_reassignable",
  "invalid_origin",
  "invalid_body",
  "builtin_satellite",
] as const;

export type RefusalKind = (typeof REFUSAL_KINDS)[number];

export interface Credential {
  id: string;
  label: string;
  issued_at: string;
  last_used_at: string | null;
}

/** 向き。`read` は読む、`write` は書く。 */
export type Direction = "read" | "write";

/** 状態。`not_approved` は最初の 2 つの AI の、承認していない読むだけ（design D8）。 */
export type KindStateName = "approved" | "pending" | "dismissed" | "not_approved";

/** 種類ごと・向きごとの状態（`GET /satellites` の `kinds`。design D14）。 */
export interface KindState {
  kind: string;
  direction: Direction;
  state: KindStateName;
  origin: string | null;
}

export interface Satellite {
  id: string;
  identifier: string;
  name: string;
  builtin: boolean;
  registered_at: string;
  removed_at: string | null;
  credentials: Credential[];
  kinds: KindState[];
  /** 宣言の行を 1 つでも持ったか。 */
  declared: boolean;
}

/** 衛星の一覧の応答。`pending_total` は全衛星の承認待ちの件数。 */
export interface SatelliteList {
  pending_total: number;
  satellites: Satellite[];
}

/** 発行の応答。`value` はこの 1 回だけ載る。 */
export interface Issued {
  id: string;
  label: string;
  issued_at: string;
  value: string;
}

/** 口の結果。400 / 409 は種別つき、それ以外の断りは種別なし。 */
export type Outcome<T> =
  | { at: "ok"; value: T }
  | { at: "refused"; status: number; kind: RefusalKind | null }
  | { at: "unreachable" };

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null;
const isStr = (v: unknown): v is string => typeof v === "string";

export function isRefusalKind(v: unknown): v is RefusalKind {
  return REFUSAL_KINDS.some((k) => k === v);
}

const STATES: readonly string[] = ["approved", "pending", "dismissed", "not_approved"];

function isKindState(v: unknown): v is KindState {
  return (
    isObj(v) &&
    isStr(v.kind) &&
    (v.direction === "read" || v.direction === "write") &&
    isStr(v.state) &&
    STATES.includes(v.state) &&
    (v.origin === null || v.origin === undefined || isStr(v.origin))
  );
}

function isCredential(v: unknown): v is Credential {
  return (
    isObj(v) && isStr(v.id) && isStr(v.label) && isStr(v.issued_at) && (v.last_used_at === null || isStr(v.last_used_at))
  );
}

export function isSatellite(v: unknown): v is Satellite {
  return (
    isObj(v) &&
    isStr(v.id) &&
    isStr(v.identifier) &&
    isStr(v.name) &&
    typeof v.builtin === "boolean" &&
    isStr(v.registered_at) &&
    (v.removed_at === null || isStr(v.removed_at)) &&
    Array.isArray(v.credentials) &&
    v.credentials.every(isCredential) &&
    Array.isArray(v.kinds) &&
    v.kinds.every(isKindState) &&
    typeof v.declared === "boolean"
  );
}

function isIssued(v: unknown): v is Issued {
  return isObj(v) && isStr(v.id) && isStr(v.label) && isStr(v.issued_at) && isStr(v.value);
}

/** 外していない衛星と外した衛星の一覧と、承認待ちの件数。読めなければ投げる。 */
export async function listSatellites(): Promise<SatelliteList> {
  const res = await fetch("/api/satellites");
  if (!res.ok) throw new Error(`status_${res.status}`);
  const body: unknown = await res.json();
  if (!isObj(body) || typeof body.pending_total !== "number") throw new Error("unexpected_shape");
  if (!Array.isArray(body.satellites) || !body.satellites.every(isSatellite)) throw new Error("unexpected_shape");
  return { pending_total: body.pending_total, satellites: body.satellites };
}

/** 承認待ちの帯・衛星の欄が、承認・見送る・取り消しの後に件数を読み直すための合図（ブラウザの中だけ）。 */
export const APPROVALS_CHANGED = "ashiato:approvals-changed";

export function notifyApprovalsChanged(): void {
  window.dispatchEvent(new Event(APPROVALS_CHANGED));
}

/** 承認待ちの帯の文。0 件なら帯は出さない（null）。 */
export function bandText(pendingTotal: number, label: (n: string) => string): string | null {
  return pendingTotal > 0 ? label(String(pendingTotal)) : null;
}

export async function call<T>(method: "POST" | "DELETE" | "PUT", path: string, body: unknown, ok: (v: unknown) => v is T): Promise<Outcome<T>> {
  try {
    const res = await fetch(path, {
      method,
      headers: body === undefined ? {} : { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    if (!res.ok) {
      let kind: RefusalKind | null = null;
      try {
        const err: unknown = await res.json();
        if (isObj(err) && isRefusalKind(err.error)) kind = err.error;
      } catch {
        // 本体が読めなくても、状態の番号で種類は分かる
      }
      return { at: "refused", status: res.status, kind };
    }
    if (res.status === 204) return { at: "ok", value: undefined as T };
    // 本文の無い 200（承認・取り消し・見送る）は値なしとして `ok` に渡す
    const value: unknown = await res.json().catch(() => undefined);
    return ok(value) ? { at: "ok", value } : { at: "unreachable" };
  } catch {
    return { at: "unreachable" };
  }
}

const isNothing = (v: unknown): v is undefined => v === undefined;

export function registerSatellite(name: string, identifier: string): Promise<Outcome<Satellite>> {
  return call("POST", "/api/satellites", { name, identifier }, isSatellite);
}

export function removeSatellite(id: string): Promise<Outcome<undefined>> {
  return call("DELETE", `/api/satellites/${id}`, undefined, isNothing);
}

/** `password` は今の画面の合言葉（発行は入れ直す。ST38 / design D14）。 */
export function issueCredential(satellite: string, label: string, password: string): Promise<Outcome<Issued>> {
  return call("POST", `/api/satellites/${satellite}/credentials`, { label, password }, isIssued);
}

export function approveKind(satellite: string, kind: string, direction: Direction, password: string): Promise<Outcome<undefined>> {
  return call("POST", `/api/satellites/${satellite}/approvals`, { kind, direction, password }, isNothing);
}

export function unapproveKind(satellite: string, kind: string, direction: Direction): Promise<Outcome<undefined>> {
  return call("DELETE", `/api/satellites/${satellite}/approvals/${kind}/${direction}`, undefined, isNothing);
}

export function dismissKind(satellite: string, kind: string, direction: Direction): Promise<Outcome<undefined>> {
  return call("POST", `/api/satellites/${satellite}/declarations/${kind}/${direction}/dismiss`, undefined, isNothing);
}

export function revokeCredential(satellite: string, credential: string): Promise<Outcome<undefined>> {
  return call("DELETE", `/api/satellites/${satellite}/credentials/${credential}`, undefined, isNothing);
}

/** 断りの日本語の理由。通ったら null。資格情報の名前の長さは、衛星の名前と同じ種別（`name_invalid`）で返るので文脈で引き分ける。 */
export function reasonOf<T>(out: Outcome<T>, context: "issue" | "other"): string | null {
  const m = msg("satellites");
  if (out.at === "ok") return null;
  if (out.at === "unreachable") return m.unreachable;
  if (out.kind === null) return m.actionFailed;
  return context === "issue" && out.kind === "name_invalid" ? m.labelInvalid : m.refusal[out.kind];
}
