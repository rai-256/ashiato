// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useState } from "react";
import { msg } from "./messages";
import { FOCUS_ATTR } from "./scheme";
import { controlStyle as control } from "./surface";
import { isMarkable, type DayRecord, type FoldRun, type WithheldBy } from "./timeline";
import { SCHEMES, SPACE, type Scheme } from "./tokens";
import { release as releaseMark, withhold as withholdMark } from "./withhold";

const m = msg("day");
const common = msg("common");

/** 画面が今出す印（付け外しが通った後の値。無ければ読み出しのまま） */
export interface RecordMark {
  withheld: boolean;
  by: WithheldBy | null;
}

/** 読み出しの記録の印（`withheld_by` が無い古い形は 1 件で付けた印として扱う）。 */
function readMark(r: DayRecord): RecordMark {
  const withheld = r.withheld === true || (r.withheld_by ?? null) !== null;
  return { withheld, by: withheld ? (r.withheld_by ?? "user") : null };
}

/** まとめての確認を指す鍵（1 件の記録の識別子と重ならない） */
const bulkKey = (run: FoldRun): string => `bulk:${run.key}`;

/**
 * 時刻順の記録の印の付け外し（ST24 / D15・D25（仮）・D31・D32・D33（仮））。
 *
 * - 付ける: 確認なし。外す: その場で確認。応答が返るまで同じボタンを押せない。失敗は元のまま、その場に出す
 * - 外す応答が件数 0 の記録は、行の記録を読み直して（`refresh`）表示を決める（滞在の印が残ったときと、先に外されていたときの両方）。
 *   まとめてでは途中で読み直さず、最後に 1 回だけ読み直す（code.md R17）
 * - 畳んだ行のまとめては、1 件の API を前の応答を待ってから 1 件ずつ呼ぶ。途中で失敗したらそこで止め、成功した分はそのまま出す
 * - 画面が出す印は、読み出し（`loaded`）が変わったら捨てて読み出しのままに戻す（滞在の印の付け外しの後の読み直しなど。code.md R8・R11）
 */
export function useRecordMarks(refresh: () => Promise<boolean>, loaded: unknown): RecordMarks {
  const [held, setHeld] = useState<{ of: unknown; marks: Record<string, RecordMark> }>({ of: loaded, marks: {} });
  const marks = held.of === loaded ? held.marks : {};
  const setMarks = (next: Record<string, RecordMark> | ((prev: Record<string, RecordMark>) => Record<string, RecordMark>)): void =>
    setHeld((prev) => {
      const base = prev.of === loaded ? prev.marks : {};
      return { of: loaded, marks: typeof next === "function" ? next(base) : next };
    });
  const [busyIds, setBusyIds] = useState<readonly string[]>([]);
  const [bulk, setBulk] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  const markOf = (r: DayRecord): RecordMark => marks[r.id] ?? readMark(r);

  /** 読み直して読み出しのままに戻す。成功したか。 */
  const reread = async (): Promise<boolean> => {
    if (!(await refresh())) return false;
    setMarks({});
    return true;
  };

  /**
   * 求め 1 件。成功したか。外す応答が件数 0 なら読み直す —— ただし `later` があれば（まとめて）読み直さずに印を立てる。
   * まとめての途中で読み直すと読み出し（`loaded`）が変わり、この描画の `setMarks` が後の記録に出す印は古い読み出しに
   * 付いたとして捨てられる（外れたのに「出さない」のまま。code.md R17）。読み直しはまとめての最後に 1 回だけ行う。
   */
  const apply = async (r: DayRecord, to: boolean, later?: { reread: boolean }): Promise<boolean> => {
    const res = await (to ? withholdMark : releaseMark)(r.id);
    if (!res.ok) return false;
    if (to) {
      setMarks((prev) => ({ ...prev, [r.id]: { withheld: true, by: "user" } }));
      return true;
    }
    if (res.count > 0) {
      setMarks((prev) => ({ ...prev, [r.id]: { withheld: false, by: null } }));
      return true;
    }
    if (later) {
      later.reread = true;
      return true;
    }
    return reread();
  };

  const one = async (r: DayRecord, to: boolean): Promise<void> => {
    if (bulk !== null || busyIds.includes(r.id)) return;
    setBusyIds((prev) => [...prev, r.id]);
    setFailed(null);
    const ok = await apply(r, to);
    setBusyIds((prev) => prev.filter((id) => id !== r.id));
    if (ok) setConfirm(null);
    else setFailed(r.id);
  };

  /** 畳んだ行のまとめて。`targets` は押した時点の対象（画面の並び順）。 */
  const many = async (key: string, targets: DayRecord[], to: boolean): Promise<void> => {
    if (bulk !== null) return;
    setBulk(key);
    setConfirm(null);
    setFailed(null);
    const later = { reread: false };
    let ok = true;
    for (const r of targets) {
      if (!(await apply(r, to, later))) {
        ok = false;
        break;
      }
    }
    if (later.reread && !(await reread())) ok = false;
    if (!ok) setFailed(key);
    setBulk(null);
  };

  /** 確認を「やめる」で閉じる。前の失敗の文言も消す（閉じた後に失敗だけが残らない。code.md R23）。 */
  const cancel = (): void => {
    setConfirm(null);
    setFailed(null);
  };

  return { markOf, busy: (id: string): boolean => bulk !== null || busyIds.includes(id), bulk, confirm, setConfirm, cancel, failed, one, many };
}

export interface RecordMarks {
  markOf: (r: DayRecord) => RecordMark;
  busy: (id: string) => boolean;
  bulk: string | null;
  confirm: string | null;
  setConfirm: (key: string | null) => void;
  cancel: () => void;
  failed: string | null;
  one: (r: DayRecord, to: boolean) => Promise<void>;
  many: (key: string, targets: DayRecord[], to: boolean) => Promise<void>;
}

/** 付いている印の記録 1 件ぶんの「出さない」の文字（閉じた行の右。色だけに頼らない）。 */
const Tag = ({ id, children }: { id: string; children: string }): React.ReactElement => (
  <span data-testid={id} style={{ flex: "none", whiteSpace: "nowrap" }}>
    {children}
  </span>
);

function Failed({ text }: { text: string }): React.ReactElement {
  return (
    <p role="alert" data-testid="withhold-failed" style={{ width: "100%", margin: "4px 0 0" }}>
      {text}
    </p>
  );
}

function Confirm({ text, busy, onCancel, onYes, scheme, testid }: { text: string; busy: boolean; onCancel: () => void; onYes: () => void; scheme: Scheme; testid: string }): React.ReactElement {
  const c = SCHEMES[scheme];
  return (
    <div data-testid={testid} style={{ width: "100%" }}>
      <p style={{ margin: 0 }}>{text}</p>
      <button type="button" aria-disabled={busy} {...{ [FOCUS_ATTR]: "" }} onClick={() => !busy && onCancel()} style={control(c)}>
        {common.cancel}
      </button>
      <button type="button" aria-disabled={busy} {...{ [FOCUS_ATTR]: "" }} onClick={() => !busy && onYes()} style={{ ...control(c), marginLeft: SPACE.targetGap }}>
        {m.withholdReleaseYes}
      </button>
    </div>
  );
}

/**
 * 時刻順の記録 1 件の右に置くもの（畳んだ行の中の 1 件も、畳まれない 1 件も同じ。D33（仮））。
 * 滞在の印だけで付いた記録（`user:span`）は外せないので、ボタンの場所に文字を出す（D32）。印の付けられない種類には何も出さない。
 */
export function RecordMarkSlot({ record, marks, scheme }: { record: DayRecord; marks: RecordMarks; scheme: Scheme }): React.ReactElement | null {
  const c = SCHEMES[scheme];
  if (!isMarkable(record)) return null;
  const mark = marks.markOf(record);
  if (mark.withheld && mark.by === "user:span") return <Tag id="record-by-span">{m.withholdBySpan}</Tag>;
  const busy = marks.busy(record.id);
  return (
    <>
      {mark.withheld && <Tag id="record-withheld">{m.withheldTag}</Tag>}
      <button
        type="button"
        data-testid="record-withhold-button"
        aria-disabled={busy}
        {...{ [FOCUS_ATTR]: "" }}
        onClick={() => !busy && (mark.withheld ? marks.setConfirm(record.id) : void marks.one(record, true))}
        style={control(c)}
      >
        {mark.withheld ? m.withholdRecordRelease : m.withholdRecord}
      </button>
      {marks.confirm === record.id && (
        <Confirm testid="record-withhold-confirm" text={m.withholdRecordConfirm} busy={busy} scheme={scheme} onCancel={marks.cancel} onYes={() => void marks.one(record, false)} />
      )}
      {marks.failed === record.id && <Failed text={m.withholdFailed} />}
    </>
  );
}

/** 畳んだ行のどれかに印があるときの、畳んだ行の右の「出さない」。 */
export function foldHasMark(run: FoldRun, marks: RecordMarks): boolean {
  return run.records.some((r) => isMarkable(r) && marks.markOf(r).withheld);
}

/**
 * 畳んだ行を開いた中の「まとめて衛星に出さない」（D15・D31）。
 * 印の無い記録があればそれらに付ける。全件に印があれば、1 件で付けた印の記録だけを数えて外す（確認は 1 回）。
 * 全件が滞在の印だけなら何も出さない（D32）。
 */
export function FoldMarkControl({ run, marks, scheme }: { run: FoldRun; marks: RecordMarks; scheme: Scheme }): React.ReactElement | null {
  const c = SCHEMES[scheme];
  const key = bulkKey(run);
  const items = run.records.filter(isMarkable);
  const unmarked = items.filter((r) => !marks.markOf(r).withheld);
  const own = items.filter((r) => marks.markOf(r).by === "user");
  const busy = marks.bulk !== null;
  if (unmarked.length === 0 && own.length === 0) return null;
  const releasing = unmarked.length === 0;
  return (
    <div data-testid="fold-withhold" style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: SPACE.targetGap, margin: "4px 0" }}>
      <button
        type="button"
        data-testid="fold-withhold-button"
        aria-disabled={busy}
        {...{ [FOCUS_ATTR]: "" }}
        onClick={() => !busy && (releasing ? marks.setConfirm(key) : void marks.many(key, unmarked, true))}
        style={control(c)}
      >
        {releasing ? m.withholdBulkRelease : m.withholdBulk}
      </button>
      {marks.confirm === key && releasing && (
        <Confirm testid="fold-withhold-confirm" text={m.withholdBulkConfirm(own.length)} busy={busy} scheme={scheme} onCancel={marks.cancel} onYes={() => void marks.many(key, own, false)} />
      )}
      {marks.failed === key && <Failed text={m.withholdBulkFailed} />}
    </div>
  );
}

/** 畳んだ行の見出しの右の「出さない」。 */
export function FoldTag({ run, marks }: { run: FoldRun; marks: RecordMarks }): React.ReactElement | null {
  return foldHasMark(run, marks) ? <Tag id="fold-withheld">{m.withheldTag}</Tag> : null;
}
