// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useRef, useState } from "react";
import { todayInTz } from "./App";
import {
  clock,
  criteriaLabel,
  dateLabel,
  duration,
  isDayView,
  isPurgeCounts,
  isPurgePreview,
  shiftDay,
  type CriteriaTag,
  type PurgePreview,
  type DayEntry,
  type NestedEntry,
  type DayView as DayData,
} from "./stays";
import {
  foldedText,
  foldRuns,
  gapText,
  isDayRecords,
  joinParts,
  placeGaps,
  reasonsLine,
  recordText,
  regionStamp,
  summaryLines,
  TIMELINE_PAIRS,
  type DayRecord,
  type FoldRun,
  type Gap,
  type Reason,
  type Summary,
  type TimelineRole,
} from "./timeline";
import { DayFeeling, dayFeelingMark, stayFeelingMark, stayFeelingText, useDayFeelings, type DayFeelingLoad, type FeelingMark } from "./DayFeeling";
import { MarkControl } from "./MarkControl";
import { msg } from "./messages";
import { FailureDetails } from "./FailureDetails";
import { FoldMarkControl, FoldTag, RecordMarkSlot, useRecordMarks, type RecordMarks } from "./RecordMarks";
import { FOCUS_ATTR, useFocusRule, useScheme } from "./scheme";
import { controlStyle as control, destructiveStyle, inputStyle, markStyle, pageStyle, titleStyle } from "./surface";
import { font, MARK_PX, MIN_TARGET_PX, RADIUS, SCHEMES, SPACE, TYPE, tone, type Scheme, type SchemeColors } from "./tokens";

// 明暗とフォーカスの輪郭は `scheme.ts` に移した（S-1 も使う）。ここから引いていた部品とテストのために同じ名前で出す
export { FOCUS_ATTR, focusRule, useFocusRule, useScheme } from "./scheme";

/** 読み出しの状態。**「読み込み中」「失敗」「滞在が無い」を分ける**（spec「読み出しの失敗と『滞在が無い』を区別する」）。 */
type Load<T> = { at: "loading" } | { at: "ok"; value: T } | { at: "failed"; why: string };

const m = msg("day");
const common = msg("common");

/** 日の移動の下の余白。気分の欄（24 px）が入っても開いてすぐ 6 行見えるよう、元の余白（`SPACE.underTools`）から詰める（ST25 の e2e が見る） */
const CONTROLS_BELOW_PX = 5;

/** 要約・事情の行間（添える文字。本文の 1.70 より詰める） */
const SUMMARY_LINE = 1.45;

/** 文字と背景の組（`TIMELINE_PAIRS`。8.3 の検査と同じ表から引く）。地の上の組は背景を描かない。 */
function paint(c: SchemeColors, role: TimelineRole): React.CSSProperties {
  const pair = TIMELINE_PAIRS[role];
  return pair.bg === "ground" ? { color: tone(c[pair.fg]) } : { color: tone(c[pair.fg]), background: tone(c[pair.bg]) };
}

/** 要約（ソースごとに 1 行。種類の文字で始まる）。消した行・要約の無い行には出ない。 */
function SummaryView({ summary, role, scheme, under }: { summary: Summary | undefined; role: TimelineRole; scheme: Scheme; under: number }): React.ReactElement | null {
  if (summary === undefined) return null;
  const lines = summaryLines(summary);
  if (lines.length === 0) return null;
  return (
    // 要約と事情は添える文字の大きさ（閉じた行を 240 px 以下・開いてすぐ 6 行に収める。spec の 1 日の画面の下限）
    // しるしの欄の下まで広げる（`under` = しるしとその右の間。幅 360 px で折り返しを減らす。design D24（仮））
    <div data-testid="summary" data-user-content style={{ marginLeft: -under, font: font(TYPE.caption, 400, SUMMARY_LINE), ...paint(SCHEMES[scheme], role) }}>
      {lines.map((l) => (
        <p key={l.key} data-testid={`summary-${l.key.split("-")[0]}`} style={{ margin: 0 }}>
          {l.text}
        </p>
      ))}
    </div>
  );
}

/** 記録なしの事情（無ければ何も出さない）。 */
function ReasonsView({ reasons, scheme }: { reasons: Reason[] | undefined; scheme: Scheme }): React.ReactElement | null {
  if (reasons === undefined || reasons.length === 0) return null;
  return (
    <p data-testid="reasons" style={{ margin: 0, font: font(TYPE.caption, 400, SUMMARY_LINE), ...paint(SCHEMES[scheme], "reason") }}>
      {reasonsLine(reasons)}
    </p>
  );
}

/** 取れていない時間の行。**種類は文字で言う**（色も枠も使わない）。 */
function GapRow({ gap, viewing, scheme }: { gap: Gap; viewing: string; scheme: Scheme }): React.ReactElement {
  const range = m.range(clock(gap.start, viewing), clock(gap.end, viewing));
  return (
    <li data-testid="row-gap" data-kind={`gap-${gap.kind}`} style={{ padding: `${SPACE.rowY}px ${SPACE.rowX}px`, margin: `0 0 ${SPACE.rowGap}px`, ...paint(SCHEMES[scheme], "gap") }}>
      {gapText(gap, range)}
    </li>
  );
}

/** 取れていない時間の行の鍵。**端末も入れる** —— 2 台の PC が同じ時刻に離席すると種類と始まりだけでは重なる。 */
function gapKey(g: Gap): string {
  return `gap-${g.kind}-${g.device_id ?? ""}-${g.start}-${g.end}`;
}

type StayDetailCount = { logical_source: string; display_name: string; count: number };
type StayDetail = { stay_id: string; start: string; end: string; counts: StayDetailCount[] };

function isStayDetail(v: unknown): v is StayDetail {
  if (typeof v !== "object" || v === null) return false;
  const o = v as Record<string, unknown>;
  return (
    typeof o.stay_id === "string" &&
    typeof o.start === "string" &&
    typeof o.end === "string" &&
    Array.isArray(o.counts) &&
    o.counts.every((count) => {
      if (typeof count !== "object" || count === null) return false;
      const c = count as Record<string, unknown>;
      return typeof c.logical_source === "string" && typeof c.display_name === "string" && typeof c.count === "number";
    })
  );
}

/**
 * S-2 の最小形（ST16 / design D8）—— 1 日の滞在の一覧。
 *
 * 行の形は深掘り Q4 の proto の出力のまま: 見出し＝時刻の範囲 / 添える値＝長さ・始まり – 終わり /
 * 「移動 42 分」/「記録なし 8:20 – 16:40」（**文字で**区別し、左端の線は補助）/ 一覧の上に作った基準。
 */
export function DayView({ date }: { date: string }): React.ReactElement {
  const scheme = useScheme();
  useFocusRule(scheme);
  const c = SCHEMES[scheme];
  const [data, setData] = useState<Load<DayData>>({ at: "loading" });
  const [reload, setReload] = useState(0);
  const feelings = useDayFeelings(date);
  // 気分の印の付け外しが通った後の値（読み直さずに出す。鍵は `day:<日>` / `stay:<滞在>`。D25（仮））。
  // 気分を読み直したら捨てて読み出しのままに戻す（古い値が読み出しに勝たない。code.md R11）
  const [feelingNow, setFeelingNow] = useState<{ of: DayFeelingLoad; marks: Record<string, boolean> }>({ of: feelings, marks: {} });
  const feelingMarks = feelingNow.of === feelings ? feelingNow.marks : {};
  const markOfFeeling = (key: string, mark: FeelingMark | null): FeelingMark | null => (mark === null ? null : { ...mark, withheld: feelingMarks[key] ?? mark.withheld });
  const setFeelingMark = (key: string) => (now: boolean): void =>
    setFeelingNow((prev) => ({ of: feelings, marks: { ...(prev.of === feelings ? prev.marks : {}), [key]: now } }));

  useEffect(() => {
    let live = true;
    setData({ at: "loading" });
    fetch(`/api/day?date=${date}`)
      .then(async (res) => {
        if (!res.ok) throw new Error(`status_${res.status}`);
        const body: unknown = await res.json();
        if (!isDayView(body)) throw new Error("unexpected_shape");
        return body;
      })
      .then((value) => live && setData({ at: "ok", value }))
      .catch((e: unknown) => live && setData({ at: "failed", why: e instanceof Error ? e.message : "unknown" }));
    return () => {
      live = false;
    };
  }, [date, reload]);

  const go = (next: string): void => {
    window.location.hash = `#/day/${next}`;
  };

  return (
    <main
      data-testid="day-view"
      data-scheme={scheme}
      style={pageStyle(c)}
    >
      <h1 data-testid="day-title" style={titleStyle(c)}>
        {m.title(dateLabel(date))}
      </h1>
      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: SPACE.targetGap, marginBottom: CONTROLS_BELOW_PX }}>
        <button type="button" {...{ [FOCUS_ATTR]: "" }} style={control(c)} onClick={() => go(shiftDay(date, -1))}>
          {m.prev}
        </button>
        <input
          type="date"
          aria-label={m.pickDate}
          {...{ [FOCUS_ATTR]: "" }}
          value={date}
          style={{ ...inputStyle(c), font: font(TYPE.caption) }}
          onChange={(e) => {
            if (/^\d{4}-\d{2}-\d{2}$/.test(e.target.value)) go(e.target.value);
          }}
        />
        <button type="button" {...{ [FOCUS_ATTR]: "" }} style={control(c)} onClick={() => go(shiftDay(date, 1))}>
          {m.next}
        </button>
      </div>

      <DayFeeling date={date} load={feelings} scheme={scheme} mark={markOfFeeling(`day:${date}`, dayFeelingMark(feelings))} onMark={setFeelingMark(`day:${date}`)} />

      {data.at === "loading" && <p data-testid="day-loading">{common.loading}</p>}
      {data.at === "failed" && (
        <div data-testid="day-error">
          <FailureDetails message={m.failed} why={data.why} />
        </div>
      )}
      {data.at === "ok" && <Entries view={data.value} scheme={scheme} future={date > todayInTz(new Date())} feelings={feelings} markOfFeeling={markOfFeeling} setFeelingMark={setFeelingMark} reload={() => setReload((n) => n + 1)} />}
    </main>
  );
}

type FeelingMarkProps = { markOfFeeling: (key: string, mark: FeelingMark | null) => FeelingMark | null; setFeelingMark: (key: string) => (now: boolean) => void };

async function readOk(path: string): Promise<unknown> {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`status_${res.status}`);
  return res.json();
}

function Entries({ view, scheme, future, feelings, markOfFeeling, setFeelingMark, reload }: { view: DayData; scheme: Scheme; future: boolean; feelings: DayFeelingLoad; reload: () => void } & FeelingMarkProps): React.ReactElement {
  const c = SCHEMES[scheme];
  const main = view.criteria[0];
  const byId = new Map<number, CriteriaTag>(view.criteria.map((t) => [t.criteria_id, t]));
  const stays = view.entries.filter((e) => e.kind === "stay").length;
  const [openId, setOpenId] = useState<string | null>(null);
  const [detail, setDetail] = useState<Load<StayDetail> | null>(null);
  const [records, setRecords] = useState<Load<DayRecord[]> | null>(null);
  const detailGeneration = useRef(0);
  const recordsPath = useRef("");
  const [actionError, setActionError] = useState<{ entryKey: string; message: string } | null>(null);
  // 印の付け外しが通った滞在の、いまの印（一覧を読み直さずに閉じた行へ出す。D25（仮））。
  // 日を読み直したら捨てて読み出しのままに戻す（古い値が読み出しに勝たない。code.md R11）
  const [withheldHeld, setWithheldHeld] = useState<{ of: DayData; marks: Record<string, boolean> }>({ of: view, marks: {} });
  const withheldNow = withheldHeld.of === view ? withheldHeld.marks : {};
  const setStayWithheld = (id: string, now: boolean): void =>
    setWithheldHeld((prev) => ({ of: view, marks: { ...(prev.of === view ? prev.marks : {}), [id]: now } }));

  const open = (entry: DayEntry): void => {
    if (entry.kind === "erased") return;
    const id = rowKey(entry);
    if (openId === id) {
      detailGeneration.current += 1;
      setOpenId(null);
      setDetail(null);
      setRecords(null);
      return;
    }
    const generation = detailGeneration.current + 1;
    detailGeneration.current = generation;
    const current = (): boolean => generation === detailGeneration.current;
    const why = (e: unknown): string => (e instanceof Error ? e.message : "unknown");
    const read = readOk;
    setOpenId(id);
    setRecords({ at: "loading" });
    // **行の実際の範囲で読む**（D7）。日をまたぐ行も前の日の側を含めて出す（`from` / `to` は日の端で切られない）
    const range = `date=${view.date}&from=${encodeURIComponent(entry.start)}&to=${encodeURIComponent(entry.end)}`;
    recordsPath.current = `/api/day/records?${range}`;
    read(recordsPath.current)
      .then((body) => {
        if (!isDayRecords(body)) throw new Error("unexpected_shape");
        return body;
      })
      .then((value) => current() && setRecords({ at: "ok", value }))
      .catch((e: unknown) => current() && setRecords({ at: "failed", why: why(e) }));
    if (entry.kind !== "stay" || entry.id === undefined) {
      setDetail(null);
      return;
    }
    setDetail({ at: "loading" });
    read(`/api/stays/detail?stay_id=${encodeURIComponent(entry.id)}`)
      .then((body) => {
        if (!isStayDetail(body)) throw new Error("unexpected_shape");
        return body;
      })
      .then((value) => current() && setDetail({ at: "ok", value }))
      .catch((e: unknown) => current() && setDetail({ at: "failed", why: why(e) }));
  };

  /** 開いている行の時刻順の記録を読み直す（印を外した応答が件数 0 のとき。D25（仮））。読めたか。 */
  const refreshRecords = async (): Promise<boolean> => {
    const generation = detailGeneration.current;
    try {
      const body = await readOk(recordsPath.current);
      if (!isDayRecords(body)) return false;
      if (generation === detailGeneration.current) setRecords({ at: "ok", value: body });
      return true;
    } catch {
      return false;
    }
  };

  /**
   * 滞在の印の付け外しが通った後（code.md R6・R8）。
   * - 外して件数 0 なら、ほかの滞在の時間帯で印が残っていることがある。日を読み直してサーバの値を出す
   *   （読めなければ日ごと読み直す。外れたと見せたままにしない）
   * - 滞在の時間の記録の印も変わる（位置・書庫の記録の滞在の印）ので、開いている時刻順の記録を読み直す
   */
  const onStayWithheld = (id: string) => (now: boolean, count: number): void => {
    setStayWithheld(id, now);
    void refreshRecords();
    if (now || count > 0) return;
    readOk(`/api/day?date=${view.date}`)
      .then((body) => {
        const entry = isDayView(body) ? body.entries.find((e) => e.id === id) : undefined;
        if (entry === undefined) throw new Error("unexpected_shape");
        setStayWithheld(id, entry.withheld === true);
      })
      .catch(() => reload());
  };

  const action = (path: string, body: Record<string, unknown>, entryKey: string): void => {
    setActionError(null);
    fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) })
      .then(async (res) => {
        if (res.status === 409 && (await res.text().catch(() => "")).trim() === "not_restorable") throw new Error("not_restorable");
        if (!res.ok) throw new Error(`status_${res.status}`);
        setOpenId(null);
        setDetail(null);
        setRecords(null);
        reload();
      })
      .catch((e: unknown) => setActionError({ entryKey, message: e instanceof Error && e.message === "not_restorable" ? m.notRestorable : m.actionFailed }));
  };
  return (
    <>
      {main !== undefined && (
        <p data-testid="criteria" style={{ color: tone(c.muted), margin: "0 0 8px" }}>
          {m.criteria(main.radius_m, main.min_minutes)}
          {view.criteria.length > 1 && m.criteriaOthers(view.criteria.slice(1).map(criteriaLabel))}
        </p>
      )}
      {/* **まだ来ていない日に「滞在はありません」と言わない**（R45）—— 事実として読まれる */}
      {stays === 0 && future && (
        <p data-testid="day-future" style={{ margin: "0 0 8px" }}>
          {m.future}
        </p>
      )}
      {stays === 0 && !future && (
        <p data-testid="day-empty" style={{ margin: "0 0 8px" }}>
          {m.empty}
        </p>
      )}
      <ol aria-label={m.listLabel} style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {view.browser_through !== undefined && (
          <li data-testid="row-browser-pending" data-kind="gap-browser" style={{ padding: `${SPACE.rowY}px ${SPACE.rowX}px`, margin: `0 0 ${SPACE.rowGap}px`, ...paint(c, "gap") }}>
            {m.browserPending(clock(view.browser_through, view.date))}
          </li>
        )}
        {placeGaps(view.entries, view.gaps ?? []).map((p) => {
          if (p.at === "gap") return <GapRow key={gapKey(p.gap)} gap={p.gap} viewing={view.date} scheme={scheme} />;
          const e = p.entry;
          return (
            <Row
              key={rowKey(e)}
              entry={e}
              viewing={view.date}
              scheme={scheme}
              feeling={e.kind === "stay" && e.id !== undefined ? stayFeelingText(feelings, e.id) : null}
              criteria={e.criteria_id !== undefined && main !== undefined && e.criteria_id !== main.criteria_id ? byId.get(e.criteria_id) : undefined}
              open={openId === rowKey(e)}
              detail={openId === rowKey(e) ? detail : null}
              records={openId === rowKey(e) ? records : null}
              onOpen={() => open(e)}
              onAction={action}
              refreshRecords={refreshRecords}
              feelingMark={e.kind === "stay" && e.id !== undefined ? markOfFeeling(`stay:${e.id}`, stayFeelingMark(feelings, e.id)) : null}
              onFeelingMark={setFeelingMark(`stay:${e.id ?? ""}`)}
              withheld={e.id !== undefined && e.id in withheldNow ? withheldNow[e.id] : e.withheld === true}
              onWithheld={onStayWithheld(e.id ?? "")}
              onPurged={reload}
              actionError={actionError}
            />
          );
        })}
      </ol>
    </>
  );
}

const ROW_BASE: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: SPACE.targetGap,
  minHeight: MIN_TARGET_PX,
  padding: `${SPACE.rowY}px ${SPACE.rowX}px`,
  margin: `0 0 ${SPACE.rowGap}px`,
  borderRadius: RADIUS.row,
};

/** 入れ子の行の字下げ（親の行より 1 段右。design D8） */
const NEST_INDENT_PX = 24;

function Row({
  entry,
  viewing,
  scheme,
  feeling,
  criteria,
  open,
  detail,
  records,
  onOpen,
  onAction,
  refreshRecords,
  feelingMark,
  onFeelingMark,
  withheld,
  onWithheld,
  onPurged,
  actionError,
}: {
  entry: DayEntry;
  viewing: string;
  scheme: Scheme;
  /** 滞在の行に添える「気分 -1 不快」（無ければ `null`。design D20） */
  feeling: string | null;
  criteria: CriteriaTag | undefined;
  open: boolean;
  detail: Load<StayDetail> | null;
  records: Load<DayRecord[]> | null;
  onOpen: () => void;
  onAction: (path: string, body: Record<string, unknown>, entryKey: string) => void;
  /** 時刻順の記録を読み直す（印を外した応答が件数 0 のとき） */
  refreshRecords: () => Promise<boolean>;
  /** 滞在の気分の印の対象（付け外しが通った後の値を含む。気分の記録が無ければ `null`） */
  feelingMark: FeelingMark | null;
  onFeelingMark: (now: boolean) => void;
  /** 出さない印があるか（付け外しが通った後の値を含む。ST24） */
  withheld: boolean;
  onWithheld: (now: boolean, count: number) => void;
  /** 本文ごと消し終えた（一覧を読み直す） */
  onPurged: () => void;
  actionError: { entryKey: string; message: string } | null;
}): React.ReactElement {
  const c = SCHEMES[scheme];
  const range = m.range(clock(entry.start, viewing), clock(entry.end, viewing));
  const long = duration(entry.start, entry.end);
  // **種類は文字で区別し、しるし（線の輪の中に記号）は添えるだけ**（design D8 / 本人の決定 2026-10-12）。
  // 移動のしるしだけ差し色（本人の決定）。どのしるしも面の 3 段すべてに 3:1 以上（NFR-23）
  const mark = <span data-mark={entry.kind} aria-hidden="true" style={markStyle(entry.kind === "move" ? c.spark : c.muted)}>{m.mark[entry.kind]}</span>;
  const entryKey = entry.id ?? entry.stay_ids?.join(",") ?? "";
  if (entry.kind === "stay") {
    return (
      <li data-testid="row-stay" data-kind="stay" style={{ ...ROW_BASE, alignItems: "flex-start", gap: SPACE.inRow, background: tone(c.surface1), border: `1px solid ${tone(c.line)}` }}>
        {mark}
        <div style={{ flex: 1, minWidth: 0 }}>
        <button
          type="button"
          aria-expanded={open}
          {...{ [FOCUS_ATTR]: "" }}
          onClick={onOpen}
          style={{ display: "block", width: "100%", minHeight: MIN_TARGET_PX, padding: 0, textAlign: "left", color: "inherit", font: "inherit", background: "transparent", border: 0 }}
        >
          <h2 style={{ font: font(TYPE.h2, 600, 1.35), margin: 0 }}>{range}</h2>
          <p style={{ margin: 0, color: tone(c.muted) }}>{m.lengthAndRange(long, range)}</p>
          {criteria !== undefined && <p data-testid="row-criteria" style={{ margin: 0, color: tone(c.muted) }}>{m.rowCriteria(criteriaLabel(criteria))}</p>}
          {feeling !== null && <p data-testid="row-feeling" style={{ margin: 0, color: tone(c.muted) }}>{feeling}</p>}
          <SummaryView summary={entry.summary} role="summaryOnStay" scheme={scheme} under={MARK_PX + SPACE.inRow} />
        </button>
        {open && <StayDetailView entry={entry} viewing={viewing} detail={detail} records={records} refreshRecords={refreshRecords} onAction={onAction} withheld={withheld} onWithheld={onWithheld} feelingMark={feelingMark} onFeelingMark={onFeelingMark} scheme={scheme} />}
        {actionError?.entryKey === entryKey && <p role="alert">{actionError.message}</p>}
        </div>
        {/* 閉じた行の右端。**文字で分かる**（色だけに頼らない。D15） */}
        {withheld && <span data-testid="row-withheld" style={{ flex: "none", color: tone(c.muted), whiteSpace: "nowrap" }}>{m.withheldTag}</span>}
      </li>
    );
  }
  if (entry.kind === "erased" && entry.purged === true) {
    // 本文ごと消した行。戻す操作も本文ごと消す操作も置かない（design D12）
    return (
      <>
        <li data-testid="row-purged" data-kind="erased" data-purged="true" style={{ ...ROW_BASE, flexWrap: "wrap", color: tone(c.muted) }}>
          {mark}
          <span>{m.purged(range)}</span>
          {(entry.late_purged ?? 0) > 0 && <span data-testid="purged-late">{m.purgedLate(entry.late_purged ?? 0)}</span>}
        </li>
        {(entry.nested ?? []).map((n) => (
          <NestedRow key={`nested-${n.start}-${n.purged ? "p" : "e"}-${n.stay_ids.join(",")}`} nested={n} viewing={viewing} scheme={scheme} mark={mark} onPurged={onPurged} />
        ))}
      </>
    );
  }
  if (entry.kind === "erased") {
    const purgeStay = entry.stay_ids?.[0];
    return (
      <li data-testid="row-erased" data-kind="erased" style={{ ...ROW_BASE, flexWrap: "wrap", color: tone(c.muted) }}>
        {mark}
        <span>{m.erased(range)}</span>
        <button type="button" {...{ [FOCUS_ATTR]: "" }} onClick={() => onAction("/api/stays/restore", { stay_ids: entry.stay_ids ?? [] }, entryKey)} style={control(c)}>
          {m.restore}
        </button>
        {purgeStay !== undefined && <PurgeControl stayId={purgeStay} viewing={viewing} scheme={scheme} onPurged={onPurged} />}
        {actionError?.entryKey === entryKey && <p role="alert" style={{ width: "100%", margin: 0 }}>{actionError.message}</p>}
      </li>
    );
  }
  return (
    <li data-testid={`row-${entry.kind}`} data-kind={entry.kind} style={{ ...ROW_BASE, alignItems: "flex-start", color: tone(c.muted) }}>
      {mark}
      <div style={{ flex: 1, minWidth: 0 }}>
        <button
          type="button"
          aria-expanded={open}
          {...{ [FOCUS_ATTR]: "" }}
          onClick={onOpen}
          style={{ display: "block", width: "100%", minHeight: MIN_TARGET_PX, padding: 0, textAlign: "left", color: "inherit", font: "inherit", background: "transparent", border: 0 }}
        >
          {entry.kind === "move" ? m.move(long) : entry.kind === "other" ? m.other(range) : m.noRecord(range)}
          {entry.kind === "move" && <span>{m.alsoRange(range)}</span>}
        </button>
        <SummaryView summary={entry.summary} role="summaryOnGround" scheme={scheme} under={MARK_PX + SPACE.targetGap} />
        <ReasonsView reasons={entry.reasons} scheme={scheme} />
        {open && <RecordsView load={records} viewing={viewing} scheme={scheme} refresh={refreshRecords} />}
      </div>
    </li>
  );
}

/**
 * 本文ごと消した区間の下の、字下げした行（design D8）。戻す口は持たない（本文ごと消した時間の中なので戻せない）。
 * 消したままの行は「本文ごと消す」だけを置き、本文ごと消した後は口も文も出さない。
 */
function NestedRow({ nested, viewing, scheme, mark, onPurged }: { nested: NestedEntry; viewing: string; scheme: Scheme; mark: React.ReactElement; onPurged: () => void }): React.ReactElement {
  const c = SCHEMES[scheme];
  const range = m.range(clock(nested.start, viewing), clock(nested.end, viewing));
  const purgeStay = nested.stay_ids[0];
  return (
    <li
      data-testid="row-nested"
      data-kind="erased"
      data-purged={nested.purged ? "true" : "false"}
      style={{ ...ROW_BASE, flexWrap: "wrap", marginLeft: NEST_INDENT_PX, color: tone(c.muted) }}
    >
      {mark}
      <span>{nested.purged ? m.purged(range) : m.erased(range)}</span>
      {!nested.purged && <span data-testid="nested-no-restore">{m.nestedNoRestore}</span>}
      {!nested.purged && purgeStay !== undefined && <PurgeControl stayId={purgeStay} viewing={viewing} scheme={scheme} onPurged={onPurged} />}
    </li>
  );
}

/** 行の開閉の鍵。滞在は `id`、ほかの行は種類と始まり（ST22 の `openId` 1 つのまま）。 */
function rowKey(entry: DayEntry): string {
  return entry.id ?? `${entry.kind}${entry.purged === true ? "-purged" : ""}-${entry.start}`;
}

type PurgeState =
  | { at: "idle" }
  | { at: "loading" }
  | { at: "failed"; message: string; why: string }
  | { at: "confirm"; preview: PurgePreview; changed: boolean };

/** 読み出して JSON にする。応答の形の検査は呼び出し側（失敗は `status_<n>`）。 */
async function readJson(res: Response): Promise<unknown> {
  return res.json().catch(() => null);
}

/**
 * 「消した」の行の「本文ごと消す」と、その場に開く確認（design D16）。
 * 確認の口で件数を数え、押したときに見せた件数を添えて消す。件数が変わって断られたら（409 `counts_changed`）、
 * 数え直された件数で確認を出し直す。**やめる・失敗では何も消えない。**
 */
function PurgeControl({ stayId, viewing, scheme, onPurged }: { stayId: string; viewing: string; scheme: Scheme; onPurged: () => void }): React.ReactElement {
  const c = SCHEMES[scheme];
  const [state, setState] = useState<PurgeState>({ at: "idle" });
  const dialog = useRef<HTMLDivElement>(null);
  const confirmingNow = state.at === "confirm";
  useEffect(() => {
    if (confirmingNow) dialog.current?.focus();
  }, [confirmingNow]);

  /** 確認の口で数えて、確認を開く。`changed` は、件数が変わって断られた後の出し直し。 */
  const begin = (changed: boolean): void => {
    setState({ at: "loading" });
    fetch(`/api/stays/purge/preview?stay_id=${encodeURIComponent(stayId)}`)
      .then(async (res) => {
        if (!res.ok) throw new Error(`status_${res.status}`);
        const body = await readJson(res);
        if (!isPurgePreview(body)) throw new Error("unexpected_shape");
        setState({ at: "confirm", preview: body, changed });
      })
      .catch((e: unknown) => setState({ at: "failed", message: m.purgeFailed, why: e instanceof Error ? e.message : "unknown" }));
  };

  const commit = (preview: PurgePreview): void => {
    fetch("/api/stays/purge", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ stay_id: stayId, expected: preview.counts, pauses: preview.pauses, remaining: preview.remaining }),
    })
      .then(async (res) => {
        if (res.ok) {
          setState({ at: "idle" });
          onPurged();
          return;
        }
        const body = (await readJson(res)) as { reason?: unknown; counts?: unknown } | null;
        if (res.status === 409 && body?.reason === "counts_changed" && isPurgeCounts(body.counts)) {
          // 止めた時間の範囲と件数も変わりうるので、確認の口から数え直す
          begin(true);
          return;
        }
        throw new Error(`status_${res.status}`);
      })
      .catch((e: unknown) => setState({ at: "failed", message: m.purgeRefused, why: e instanceof Error ? e.message : "unknown" }));
  };

  return (
    <>
      <button type="button" {...{ [FOCUS_ATTR]: "" }} onClick={() => begin(false)} disabled={state.at === "loading"} style={destructiveStyle(c)}>
        {m.purge}
      </button>
      {state.at === "loading" && <p style={{ width: "100%", margin: 0 }}>{m.purgeLoading}</p>}
      {state.at === "failed" && <div data-testid="purge-failed" style={{ width: "100%", margin: 0 }}><FailureDetails message={state.message} why={state.why} /></div>}
      {state.at === "confirm" && (
        <div
          ref={dialog}
          role="alertdialog"
          aria-label={m.purgeLabel}
          tabIndex={-1}
          data-testid="purge-confirm"
          style={{ width: "100%", boxSizing: "border-box", padding: `${SPACE.rowY}px ${SPACE.rowX}px`, background: tone(c.surface2), borderRadius: RADIUS.row, color: tone(c.text) }}
        >
          {state.changed && <p data-testid="purge-changed" style={{ margin: 0 }}>{m.purgeChanged}</p>}
          <p style={{ margin: 0 }}>{m.purgeRange(m.range(clock(state.preview.range.start, viewing), clock(state.preview.range.end, viewing)))}</p>
          {state.preview.pauses.map((p) => (
            <p key={`${p.start}-${p.end}`} data-testid="purge-pause" style={{ margin: 0 }}>{m.purgePause(m.range(clock(p.start, viewing), clock(p.end, viewing)), p)}</p>
          ))}
          {state.preview.remaining.map((p) => (
            <p key={`${p.start}-${p.end}`} data-testid="purge-kept" style={{ margin: 0 }}>{m.purgeKept(m.range(clock(p.start, viewing), clock(p.end, viewing)), p)}</p>
          ))}
          <p data-testid="purge-counts" style={{ margin: 0 }}>{m.purgeCounts(state.preview.counts)}</p>
          {(state.preview.visible_overlaps ?? 0) > 0 && (
            <p data-testid="purge-visible" style={{ margin: 0 }}>{m.purgeVisible(state.preview.visible_overlaps ?? 0)}</p>
          )}
          <p data-testid="purge-remains" style={{ margin: 0 }}>{purgeRemainsText(state.preview)}</p>
          <button type="button" {...{ [FOCUS_ATTR]: "" }} onClick={() => setState({ at: "idle" })} style={control(c)}>{common.cancel}</button>
          <button type="button" {...{ [FOCUS_ATTR]: "" }} onClick={() => commit(state.preview)} style={{ ...destructiveStyle(c), marginLeft: SPACE.targetGap }}>{m.purge}</button>
        </div>
      )}
    </>
  );
}

/** 消えずに残るものの文（口が返した名前から引く。書き直しまでディスクに残る痕跡は末尾の文で言う）。 */
function purgeRemainsText(preview: PurgePreview): string {
  const kept: string[] = [];
  if (preview.remains.includes("archive_copies")) kept.push(m.purgeRemains.archive_copies(preview.copies));
  if (preview.remains.includes("user_folder_archives")) kept.push(m.purgeRemains.user_folder_archives());
  if (preview.remains.includes("export_files")) kept.push(m.purgeRemains.export_files());
  return m.purgeRemainsLine(kept, preview.remains.includes("nightly_rewrite"));
}

/** 記録 1 件の行の文字。時刻は Asia/Tokyo。地域が違えば地域の時刻を添える。 */
function recordLine(r: DayRecord, viewing: string): string {
  return `${clock(r.start, viewing)}${regionStamp(r.tz_id, r.start)} ${recordText(r)}`;
}

/** 時刻順の記録 1 件の行（文字と、右に印の操作。滞在の印だけの記録はボタンの場所に文字。D32・D33（仮））。 */
function RecordItem({ record, text, marks, scheme }: { record: DayRecord; text: string; marks: RecordMarks; scheme: Scheme }): React.ReactElement {
  return (
    <li style={{ margin: 0, display: "flex", flexWrap: "wrap", alignItems: "center", gap: SPACE.targetGap }}>
      <span data-user-content style={{ flex: 1, minWidth: 0 }}>{text}</span>
      <RecordMarkSlot record={record} marks={marks} scheme={scheme} />
    </li>
  );
}

/** 開いた中身（時刻順の記録）。同じアプリの連続は畳み、畳んだ行も一度に 1 つ開く（D8）。 */
function RecordsView({ load, viewing, scheme, refresh }: { load: Load<DayRecord[]> | null; viewing: string; scheme: Scheme; refresh: () => Promise<boolean> }): React.ReactElement | null {
  const [foldOpen, setFoldOpen] = useState<string | null>(null);
  const marks = useRecordMarks(refresh, load);
  if (load === null) return null;
  if (load.at === "loading") return <p>{m.recordsLoading}</p>;
  if (load.at === "failed") return <FailureDetails message={m.recordsFailed} why={load.why} />;
  const c = SCHEMES[scheme];
  return (
    <ol
      data-testid="records"
      aria-label={m.recordsLabel}
      style={{ listStyle: "none", margin: "8px 0 0", padding: `${SPACE.rowY}px ${SPACE.rowX}px`, borderRadius: RADIUS.row, ...paint(c, "detail") }}
    >
      {foldRuns(load.value).map((f) =>
        f.at === "one" ? (
          <RecordItem key={f.record.id} record={f.record} text={recordLine(f.record, viewing)} marks={marks} scheme={scheme} />
        ) : (
          <FoldedRow key={f.key} run={f} viewing={viewing} open={foldOpen === f.key} onToggle={() => setFoldOpen(foldOpen === f.key ? null : f.key)} marks={marks} scheme={scheme} c={c} />
        ),
      )}
    </ol>
  );
}

function FoldedRow({ run, viewing, open, onToggle, marks, scheme, c }: { run: FoldRun; viewing: string; open: boolean; onToggle: () => void; marks: RecordMarks; scheme: Scheme; c: SchemeColors }): React.ReactElement {
  return (
    <li style={{ margin: 0 }}>
      <div style={{ display: "flex", alignItems: "center", gap: SPACE.targetGap }}>
        <button
          type="button"
          aria-expanded={open}
          {...{ [FOCUS_ATTR]: "" }}
          onClick={onToggle}
          style={{ display: "block", flex: 1, minWidth: 0, minHeight: MIN_TARGET_PX, padding: 0, textAlign: "left", font: "inherit", border: 0, ...paint(c, "folded") }}
        >
          {foldedText(run, m.range(clock(run.start, viewing), clock(run.end, viewing)))}
        </button>
        <FoldTag run={run} marks={marks} />
      </div>
      {open && (
        <>
          <FoldMarkControl run={run} marks={marks} scheme={scheme} />
          <ol data-testid="fold-records" style={{ listStyle: "none", margin: 0, padding: "0 0 0 12px" }}>
            {run.records.map((r) => (
              <RecordItem key={r.id} record={r} text={`${clock(r.start, viewing)}${regionStamp(r.tz_id, r.start)} ${joinParts([r.title, r.domain])}`} marks={marks} scheme={scheme} />
            ))}
          </ol>
        </>
      )}
    </li>
  );
}


/** 件数の題。**位置の記録は「場所」**（D23（仮））—— ソースの表示名（`携帯端末の位置`）は出さない。 */
function countTitle(count: StayDetailCount): string {
  return count.logical_source === "c01-location" ? m.locationTitle : count.display_name;
}

type StayDetailProps = {
  entry: DayEntry;
  viewing: string;
  detail: Load<StayDetail> | null;
  records: Load<DayRecord[]> | null;
  refreshRecords: () => Promise<boolean>;
  onAction: (path: string, body: Record<string, unknown>, entryKey: string) => void;
  withheld: boolean;
  onWithheld: (now: boolean, count: number) => void;
  feelingMark: FeelingMark | null;
  onFeelingMark: (now: boolean) => void;
  scheme: Scheme;
};

function StayDetailView({ entry, viewing, detail, records, refreshRecords, onAction, withheld, onWithheld, feelingMark, onFeelingMark, scheme }: StayDetailProps): React.ReactElement {
  const [confirming, setConfirming] = useState(false);
  const counts = detail?.at === "ok" ? detail.value.counts : [];
  const c: SchemeColors = SCHEMES[scheme];
  return (
    <div data-testid="stay-detail" style={{ marginTop: 8, padding: `${SPACE.rowY}px ${SPACE.rowX}px`, background: tone(c.surface2), borderRadius: RADIUS.row }}>
      <RecordsView load={records} viewing={viewing} scheme={scheme} refresh={refreshRecords} />
      {detail?.at === "loading" && <p>{m.detailLoading}</p>}
      {detail?.at === "failed" && <FailureDetails message={m.detailFailed} why={detail.why} />}
      {detail?.at === "ok" && <div>{counts.map((count) => <p key={count.logical_source} style={{ margin: 0 }}>{m.detailCount(countTitle(count), count.count)}</p>)}</div>}
      {/* 滞在の気分（気分を書いた滞在だけ。滞在そのものの印とは別。D30（仮）） */}
      {detail?.at === "ok" && feelingMark !== null && (
        <div data-testid="stay-feeling">
          <p style={{ margin: "8px 0 0", color: tone(c.muted) }}>{m.withholdStayFeeling}</p>
          <MarkControl id={feelingMark.id} withheld={feelingMark.withheld} onChange={onFeelingMark} confirmText={m.withholdStayFeelingConfirm} scheme={scheme} prefix="stay-feeling-withhold" />
        </div>
      )}
      {detail?.at === "ok" && entry.id !== undefined && <MarkControl id={entry.id} withheld={withheld} onChange={onWithheld} confirmText={m.withholdReleaseConfirm} scheme={scheme} />}
      {detail?.at === "ok" && !confirming ? (
        <button type="button" onClick={() => setConfirming(true)} style={{ ...destructiveStyle(c), marginTop: 8 }}>
          {m.erase}
        </button>
      ) : detail?.at === "ok" && confirming ? (
        <div data-testid="erase-confirm" style={{ marginTop: 8 }}>
          <p>{m.eraseConfirm(counts.find((count) => count.logical_source === "c01-location")?.count ?? 0)}</p>
          <button type="button" onClick={() => setConfirming(false)} style={control(c)}>{common.cancel}</button>
          <button type="button" onClick={() => onAction("/api/stays/erase", { stay_id: entry.id }, entry.id ?? "")} style={{ ...destructiveStyle(c), marginLeft: SPACE.targetGap }}>{m.eraseYes}</button>
        </div>
      ) : null}
    </div>
  );
}
