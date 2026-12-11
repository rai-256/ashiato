// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 種類の登録簿（`GET /kinds`）と、論理ソースの種類を選び直す口（`PUT /sources/{logical_source}/kind`）の型と呼び手。
 * 承認の欄の並べ方（承認待ちを頭に寄せる）もここに置く（ST38 / design D9・D14）。
 *
 * **入れたパスワードはこのファイルの外へ出さない**（保存領域・URL・ログに載せない）。
 */
import { call, type Direction, type KindState, type Outcome } from "./satellites";

export interface KindSource {
  logical_source: string;
  display_name: string;
  reassignable: boolean;
}

export interface KindField {
  source: string;
  part: string;
  path: string;
}

export interface Kind {
  name: string;
  display_name: string;
  field_only: boolean;
  sources: KindSource[];
  fields: KindField[];
}

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null;
const isStr = (v: unknown): v is string => typeof v === "string";

function isKind(v: unknown): v is Kind {
  return (
    isObj(v) &&
    isStr(v.name) &&
    isStr(v.display_name) &&
    typeof v.field_only === "boolean" &&
    Array.isArray(v.sources) &&
    v.sources.every(
      (s: unknown) => isObj(s) && isStr(s.logical_source) && isStr(s.display_name) && typeof s.reassignable === "boolean",
    ) &&
    Array.isArray(v.fields) &&
    v.fields.every((f: unknown) => isObj(f) && isStr(f.source) && isStr(f.part) && isStr(f.path))
  );
}

/** 種類の登録簿（番号の順）。読めなければ投げる。 */
export async function listKinds(): Promise<Kind[]> {
  const res = await fetch("/api/kinds");
  if (!res.ok) throw new Error(`status_${res.status}`);
  const body: unknown = await res.json();
  if (!isObj(body) || !Array.isArray(body.kinds) || !body.kinds.every(isKind)) throw new Error("unexpected_shape");
  return body.kinds;
}

/** `password` は `unclassified` 以外へ選び直すときだけ要る。 */
export function reassignKind(logicalSource: string, kind: string, password: string | null): Promise<Outcome<undefined>> {
  const body = password === null ? { kind } : { kind, password };
  return call("PUT", `/api/sources/${encodeURIComponent(logicalSource)}/kind`, body, (v): v is undefined => v === undefined);
}

/** 承認待ちの件数（向きごとに数える）。 */
export function pendingCount(kinds: readonly KindState[]): number {
  return kinds.filter((k) => k.state === "pending").length;
}

export interface KindGroup {
  kind: string;
  /** 読む → 書くの順。 */
  rows: KindState[];
  pending: number;
}

/**
 * 承認の欄の並べ方。**承認待ちのある種類を頭に寄せ**、それぞれの中は登録簿の番号の順（登録簿に無い名前は後ろ）。
 * 種類の中は読む → 書くの順。
 */
export function arrangeKinds(kinds: readonly KindState[], registry: readonly Kind[]): KindGroup[] {
  const order = new Map(registry.map((k, i) => [k.name, i] as const));
  const rank = (name: string): number => order.get(name) ?? Number.MAX_SAFE_INTEGER;
  const groups = new Map<string, KindGroup>();
  for (const k of kinds) {
    const g = groups.get(k.kind) ?? { kind: k.kind, rows: [], pending: 0 };
    g.rows.push(k);
    if (k.state === "pending") g.pending += 1;
    groups.set(k.kind, g);
  }
  const dir = (d: Direction): number => (d === "read" ? 0 : 1);
  for (const g of groups.values()) g.rows.sort((a, b) => dir(a.direction) - dir(b.direction));
  return [...groups.values()].sort((a, b) => Number(b.pending > 0) - Number(a.pending > 0) || rank(a.kind) - rank(b.kind));
}

const matches = (pattern: string, source: string): boolean =>
  pattern.endsWith("*") ? source.startsWith(pattern.slice(0, -1)) : pattern === source;

/**
 * 種類の中身の論理ソースの欄のうち、**別の種類**に属するものの種類の名前（登録簿の順）。
 * 「居た位置と URL の座標は「位置」として扱います」を出すかどうかの元。
 */
export function foreignFieldKinds(kind: Kind, registry: readonly Kind[]): string[] {
  return registry
    .filter((other) => other.name !== kind.name)
    .filter((other) => other.fields.some((f) => kind.sources.some((s) => matches(f.source, s.logical_source))))
    .map((other) => other.name);
}
