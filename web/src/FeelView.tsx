// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useMemo, useRef, useState } from "react";
import { todayInTz } from "./App";
import { readIngestResponse } from "./attributes";
import {
  atLabel,
  buildFeeling,
  calendarDays,
  countNoteChars,
  hasControlChar,
  ingestFeelingItem,
  isFeelingsView,
  NOTE_MAX_CHARS,
  phaseOf,
  scaleValue,
  signed,
  stayRows,
  valenceWord,
  type BuiltFeeling,
  type DayBucket,
  type Feeling,
  type FeelingsView,
  type Scale,
  type StayRow,
} from "./feelings";
import { Calendar, historyLine, keepFocus, ReminderSetting, ScaleRow, StayRows, type CalendarLoad, type StaysLoad } from "./FeelParts";
import { msg } from "./messages";
import { WhyDetails } from "./FailureDetails";
import { FOCUS_ATTR, useFocusRule, useScheme } from "./scheme";
import { controlStyle, inputStyle, linkButtonStyle, linkStyle, pageStyle, sectionStyle, titleStyle } from "./surface";
import { clock, dateLabel, isDayView, shiftDay, type DayEntry } from "./stays";
import { DESTRUCTIVE_TARGET_PX, font, MIN_TARGET_PX, SCHEMES, SPACE, TYPE, tone } from "./tokens";
import { useLeave, type LeaveAction } from "./leave";

const m = msg("feel");

type Load = { at: "loading" } | { at: "ok"; value: FeelingsView } | { at: "failed" };

/** いま選ばれている値（押した値が、読み出した最新より優先する）。 */
interface Pick {
  v: number | null;
  e: number | null;
}

/** 届かなかった 1 件。**送り直しは組み直さずこの原文を送る**（乱数が変わると 2 件になる）。 */
interface Pending {
  /** 対象の鍵。日の記録は "day"、滞在の行は滞在の id。対象ごとに 1 件だけ持つ */
  key: string;
  built: BuiltFeeling;
  v: number;
  note: string;
  at: Date;
  /** 滞在の行で押した 1 件の、時刻の範囲（保存の知らせに出す）。日の記録には無い */
  stayRange?: string;
}

interface Notice {
  bad: boolean;
  text: string;
  /** 知らない種別で断られたときの種別の名前。文には入れず「詳しく」を開いたときだけ出す（CH31 R32） */
  why?: string;
}

const EMPTY_DAY: DayBucket = { latest: { before: null, after: null }, records: [] };

const without = (all: Record<string, Pending>, key: string): Record<string, Pending> => {
  return Object.fromEntries(Object.entries(all).filter(([k]) => k !== key));
};

/** 空白だけのひとことは「無い」と同じ（原文の組み立てと同じ規則）。 */
const norm = (note: string): string => (note.trim() === "" ? "" : note);

const numberText = (n: number): string => n.toLocaleString("en-US");

/** 暦に無い日付のアドレス。**書く操作は出さない**。 */
export function FeelInvalid({ raw }: { raw: string }): React.ReactElement {
  const scheme = useScheme();
  const c = SCHEMES[scheme];
  return (
    <main data-testid="feel-invalid" data-scheme={scheme} style={pageStyle(c)}>
      <p role="alert">{m.invalidDate(raw)}</p>
      <a href="#/feel" style={linkStyle(c)}>
        {m.toToday}
      </a>
    </main>
  );
}

/**
 * S-3 主観入力の画面（ST17 / design D12）—— **押した瞬間に保存する**。
 *
 * 快–不快を押す・元気さを押す・ひとことを変えて欄を離れる（か「ひとことを残す」）たびに、
 * その時点の値で記録を 1 件積む。ひとことが上限を超えている間は、どの操作でも送らない。
 * `date` が `null` のときは暦の今日（`Asia/Tokyo`。夜中も暦の今日）。
 */
export function FeelView({ date }: { date: string | null }): React.ReactElement {
  const scheme = useScheme();
  useFocusRule(scheme);
  const c = SCHEMES[scheme];
  const [target] = useState(() => date ?? todayInTz(new Date()));
  const [load, setLoad] = useState<Load>({ at: "loading" });
  const [now, setNow] = useState(() => new Date());
  const [tick, setTick] = useState(0);
  const [pick, setPick] = useState<Pick | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [pending, setPending] = useState<Record<string, Pending>>({});
  const [historyOpen, setHistoryOpen] = useState(false);
  const [leaveAction, setLeaveAction] = useState<LeaveAction | null>(null);
  const [inFlight, setInFlight] = useState(0);
  const [valueInFlight, setValueInFlight] = useState(0);
  const [stayValueInFlight, setStayValueInFlight] = useState(0);
  const [noteInFlight, setNoteInFlight] = useState(0);
  const leaveDialogRef = useRef<HTMLDivElement>(null);
  const valueInFlightRef = useRef(0);
  // 上限超過で保留した値は、欄を直して送るときにも値を含む。通常の保存済みの値とは分ける（R18）。
  const heldValueRef = useRef(false);
  /** `heldValueRef` と同じ印を描画にも使う（離れる確かめの一覧に値を出す。review/code.md R34） */
  const [heldValue, setHeldValue] = useState(false);
  const leaveCancelRef = useRef<HTMLButtonElement>(null);
  const leaveDiscardRef = useRef<HTMLButtonElement>(null);
  const dirtyRef = useRef(false);
  const waitingForFlightRef = useRef(false);
  const { registerLeaveGuard } = useLeave();
  /** 滞在の行で押した値（読み出した最新より優先する） */
  const [stayPicks, setStayPicks] = useState<Record<string, number>>({});
  const days = calendarDays(target);
  /** 最後に送った（送ろうとした）ひとこと。欄を離れたとき、これと違えば送る。`null` = まだ送っていない */
  const sentNote = useRef<string | null>(null);
  /**
   * 対象ごとに、最後に押して送った 1 件（送り直しでは変えない）。応答は押した順に返るとは限らないので、
   * 返ってきた 1 件がまだ最後に押したものかで、印・送り直し・ひとことの控えを動かすかを決める（review/code.md R10・R17・R18・R21）
   */
  const lastSent = useRef<Record<string, Pending>>({});
  const dayTarget = { kind: "day", date: target } as const;
  const phase = phaseOf(dayTarget, now);
  const day = (load.at === "ok" ? load.value.days.find((d) => d.date === target)?.day : undefined) ?? EMPTY_DAY;
  const latest: Feeling | null = day.latest[phase];
  /** 最後に送ったひとこと。まだ送っていなければ開いたときに出したひとこと（spec (1)。review/code.md R33） */
  const lastNote = sentNote.current ?? latest?.note ?? "";
  const noteDirty = draft !== null && norm(draft) !== norm(lastNote);
  const pendingKeys = Object.keys(pending);
  const valueDirty = valueInFlight > 0 || stayValueInFlight > 0 || (pick?.v === null && pick?.e !== null) || heldValue;
  const dirty = inFlight > 0 || valueDirty || pendingKeys.length > 0 || noteDirty;
  dirtyRef.current = dirty;
  const leaveParts = [
    noteDirty || noteInFlight > 0 ? m.leavePart.note : null,
    valueDirty || pendingKeys.length > 0 ? m.leavePart.value : null,
    pendingKeys.length > 0 ? m.leavePart.pending : null,
  ].filter((part): part is string => part !== null);
  const askBeforeLeave = (action: LeaveAction): void => {
    if (dirtyRef.current) {
      waitingForFlightRef.current = inFlight > 0;
      setLeaveAction(() => action);
    }
    else action();
  };

  useEffect(() => registerLeaveGuard((action) => {
    if (dirtyRef.current) {
      waitingForFlightRef.current = inFlight > 0;
      setLeaveAction(() => action);
    }
    else action();
  }), [inFlight, registerLeaveGuard]);
  useEffect(() => {
    if (leaveAction !== null) leaveCancelRef.current?.focus();
  }, [leaveAction]);
  useEffect(() => {
    if (leaveAction === null) return;
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") {
        event.preventDefault();
        setLeaveAction(null);
      }
      if (event.key === "Tab") {
        const first = leaveCancelRef.current;
        const last = leaveDiscardRef.current;
        if (first === null || last === null) return;
        if (!leaveDialogRef.current?.contains(document.activeElement)) {
          event.preventDefault();
          first.focus();
          return;
        }
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        }
        else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [leaveAction]);
  useEffect(() => {
    dirtyRef.current = dirty;
    if (!dirty) return;
    const onBeforeUnload = (event: BeforeUnloadEvent): void => {
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [inFlight, pending, draft, pick]);
  useEffect(() => {
    if (leaveAction !== null && waitingForFlightRef.current && !dirtyRef.current) {
      const action = leaveAction;
      waitingForFlightRef.current = false;
      setLeaveAction(null);
      action();
    }
  }, [inFlight, pending, draft, pick, leaveAction]);

  /**
   * 主観の読み出しは、対象の日で終わる 30 日の 1 回だけ（design D8）。日の欄・暦・滞在の行の押された状態をその応答から出す。
   * 失敗したら日の欄と暦の両方が失敗を出す（片方だけ成功して「未記入」に見えることがない）。
   */
  const first = days[0] ?? target;
  useEffect(() => {
    let live = true;
    fetch(`/api/feelings?from=${first}&to=${target}`)
      .then(async (res) => {
        if (!res.ok) throw new Error(`status_${res.status}`);
        const body: unknown = await res.json();
        if (!isFeelingsView(body)) throw new Error("unexpected_shape");
        return body;
      })
      .then((value) => {
        if (!live) return;
        setNow(new Date());
        setLoad({ at: "ok", value });
      })
      .catch(() => {
        if (live) setLoad({ at: "failed" });
      });
    return () => {
      live = false;
    };
  }, [first, target, tick]);

  const calendar = useMemo<CalendarLoad>(() => (load.at === "ok" ? { at: "ok", days: load.value.days } : load), [load]);

  /** 対象の日の滞在（`kind: "stay"`）。消した・吸収された滞在は `/stays` に出ない。 */
  const [staysRaw, setStaysRaw] = useState<{ at: "loading" } | { at: "ok"; entries: DayEntry[] } | { at: "failed" }>({ at: "loading" });
  useEffect(() => {
    let live = true;
    fetch(`/api/stays?date=${target}`)
      .then(async (res) => {
        if (!res.ok) throw new Error(`status_${res.status}`);
        const body: unknown = await res.json();
        if (!isDayView(body)) throw new Error("unexpected_shape");
        return body;
      })
      .then((value) => live && setStaysRaw({ at: "ok", entries: value.entries }))
      .catch(() => live && setStaysRaw({ at: "failed" }));
    return () => {
      live = false;
    };
  }, [target]);

  const stays = useMemo<StaysLoad>(() => {
    if (staysRaw.at !== "ok") return staysRaw;
    if (calendar.at === "loading") return { at: "loading" };
    // 記録の読み出しに失敗しても、滞在の行そのものは出す（押された状態が無いだけ）
    const feelingDays = calendar.at === "ok" ? calendar.days : [];
    const hidden = feelingDays.find((d) => d.date === target)?.hidden_stay_records ?? 0;
    return { at: "ok", rows: stayRows(staysRaw.entries, feelingDays, target), hidden };
  }, [staysRaw, calendar, target]);

  const goto = (to: string): void => askBeforeLeave(() => { window.location.hash = `#/feel/${to}`; });

  const title = (
    <>
      <a
        href={`#/day/${target}`}
        data-testid="feel-back-to-day"
        {...{ [FOCUS_ATTR]: "" }}
        style={{ ...linkStyle(c), display: "inline-flex", alignItems: "center", minHeight: MIN_TARGET_PX, marginBottom: SPACE.rowGap }}
        onClick={(event) => { if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button !== 0) return; event.preventDefault(); askBeforeLeave(() => { window.location.hash = `#/day/${target}`; }); }}
      >
        {m.backToDay(Number(target.slice(5, 7)), Number(target.slice(8, 10)))}
      </a>
      <div style={{ display: "flex", alignItems: "center", gap: SPACE.rowX, marginBottom: SPACE.underTitle }}>
      <button
        type="button"
        aria-label={m.prevDay}
        data-testid="feel-prev"
        {...{ [FOCUS_ATTR]: "" }}
        style={controlStyle(c)}
        onClick={() => goto(shiftDay(target, -1))}
      >
        {m.prevMark}
      </button>
      <h1 data-testid="feel-title" style={{ ...titleStyle(c), margin: 0, flex: 1, textAlign: "center" }}>
        <time dateTime={target}>{m.title(dateLabel(target))}</time>
      </h1>
      <button
        type="button"
        aria-label={m.nextDay}
        data-testid="feel-next"
        {...{ [FOCUS_ATTR]: "" }}
        style={controlStyle(c)}
        onClick={() => goto(shiftDay(target, 1))}
      >
        {m.nextMark}
      </button>
      </div>
    </>
  );

  if (load.at === "loading") {
    return (
      <main data-testid="feel-view" data-scheme={scheme} data-ready="false" style={pageStyle(c)}>
        {title}
        <p data-testid="feel-loading">{m.loading}</p>
      </main>
    );
  }

  const otherPhase = phase === "before" ? "after" : "before";
  const other: Feeling | null = day.latest[otherPhase];
  const otherValence = scaleValue(other, "valence");

  const curV = pick?.v ?? scaleValue(latest, "valence");
  const curE = pick?.e ?? scaleValue(latest, "energy");
  const note = draft ?? latest?.note ?? "";
  const length = countNoteChars(note);
  const over = length > NOTE_MAX_CHARS;


  /** 組んだ原文を送る。結果は「保存した」「断られた」「届かなかった」の 3 つに分ける（ST19 の D9 と同じ読み方）。 */
  const post = async (p: Pending, restoreNote: string | null, crossed = false, noteOnly = false, hasNoteChange = false): Promise<void> => {
    const hasDayValue = p.key === "day" && !noteOnly;
    const hasStayValue = p.stayRange !== undefined;
    setInFlight((n) => n + 1);
    if (hasDayValue) {
      valueInFlightRef.current += 1;
      setValueInFlight((n) => n + 1);
    }
    if (hasStayValue) setStayValueInFlight((n) => n + 1);
    if (hasNoteChange) setNoteInFlight((n) => n + 1);
    setNotice(null);
    // 失敗したとき、ひとことの控えを送る前に戻すのは、日の欄の 1 件がまだ最後に押したものだけ。滞在の行は控えに触れない
    // （返事待ちの間に日の欄で送って受理されたひとことを、古い控えで上書きしない。R21）
    const restore = (): void => {
      if (p.key === "day" && lastSent.current.day === p) sentNote.current = restoreNote;
    };
    try {
      const res = await fetch("/api/ingest", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify([ingestFeelingItem(p.built)]),
      });
      const outcome = await readIngestResponse(res);
      if (outcome.at === "accepted") {
        // 外すのは、この 1 件の送り直しか、この 1 件が最後に押したもの（後から押した値を上書きした）のときだけ。
        // 返事待ちの間に後から押して届かなかった値の送り直しは残す（R10・R17）
        setPending((all) => (all[p.key] === p || lastSent.current[p.key] === p ? without(all, p.key) : all));
        // 送り直しで届いた「日」の記録のひとことも、送ったものとして覚える（覚えないと欄を離れたときに同じひとことをもう一度送る）
        if (p.key === "day") sentNote.current = p.note;
        const value = `${signed(p.v)} ${valenceWord(p.v)}`;
        const saved = p.stayRange === undefined ? m.saved(value, atLabel(p.at), target) : m.savedStay(value, atLabel(p.at), p.stayRange);
        // 日の終わりをまたいで「後」として残したときだけ、画面の「いま」を記入の日時に進めて知らせる（design D6）
        // 直後の読み直し（`setTick`）が成功すると `setNow(new Date())` で上書きされる。ここが効くのは、読み直しが返るまでの間と、
        // 読み直しが失敗したとき —— その間も画面が「後」の欄を出し、押した値が「前」の欄の表示に戻って見えなくならないようにするため
        if (crossed) setNow(p.at);
        setNotice({ bad: false, text: crossed ? `${saved} ${m.keptAsReview}` : saved });
        setTick((t) => t + 1);
        return;
      }
      restore();
      if (outcome.at === "rejected") {
        // 外すのはこの 1 件の送り直しだけ。返事待ちの間に同じ対象で後から押して届かなかった値は、送り直しを待ったまま残す（review/code.md R4）
        setPending((all) => (all[p.key] === p ? without(all, p.key) : all));
        // 滞在の行は、断られた値の押された印を外す（画面が最後に読んだ最新の記録の値、無ければ何も押されていない状態に戻る。design D5）。
        // 印を外すのは、断られた 1 件がその行で最後に押したものだけ —— 返事待ちの間に後から押した値の印は、値が同じでも消さない
        // （応答の届く順が押した順と入れ替わる。R4・R18）。届かなかったときは外さない（送り直しを待つ値）。日の欄（`pick`）は断られても残す。
        if (p.stayRange !== undefined && lastSent.current[p.key] === p)
          setStayPicks((picks) => Object.fromEntries(Object.entries(picks).filter(([k]) => k !== p.key)));
        const kind = outcome.kind;
        const known = kind === "invalid_note" || kind === "invalid_feeling_target";
        setNotice({
          ...(known ? {} : { why: kind }),
          bad: true,
          text:
            kind === "invalid_note"
              ? // サーバは長すぎるのも制御文字も同じ種別で断る。送ったひとことで選び分ける（design D22（仮））
                hasControlChar(p.note)
                ? m.rejection.invalid_note_control
                : m.rejection.invalid_note(numberText(NOTE_MAX_CHARS))
              : kind === "invalid_feeling_target"
                ? m.rejection.invalid_feeling_target
                : m.rejectedOther,
        });
        return;
      }
      setPending((all) => ({ ...all, [p.key]: p }));
      setNotice({ bad: true, text: m.unreachable });
    } catch {
      restore();
      setPending((all) => ({ ...all, [p.key]: p }));
      setNotice({ bad: true, text: m.unreachable });
    } finally {
      setInFlight((n) => n - 1);
      if (hasDayValue) {
        valueInFlightRef.current -= 1;
        setValueInFlight((n) => n - 1);
      }
      if (hasStayValue) setStayValueInFlight((n) => n - 1);
      if (hasNoteChange) setNoteInFlight((n) => n - 1);
    }
  };

  /** 新しい操作 = 新しい原文。前の原文は届いていないので 1 件も増えていない。 */
  const submit = (v: number, e: number | null, noteOnly = false): void => {
    const scales: Scale[] = [{ id: "valence", version: 1, value: v }];
    if (e !== null) scales.push({ id: "energy", version: 1, value: e });
    const at = new Date();
    const built = buildFeeling(dayTarget, scales, note, at);
    const previous = sentNote.current;
    const hasNoteChange = norm(note) !== norm(lastNote);
    sentNote.current = note;
    // 押したときに画面が「前」を出していて、記入の日時では「後」なら知らせる。送り直しは原文を送るだけで判定しない（design D6）
    const crossed = phase === "before" && phaseOf(dayTarget, at) === "after";
    const sent: Pending = { key: "day", built, v, note, at };
    lastSent.current.day = sent;
    heldValueRef.current = false;
    setHeldValue(false);
    void post(sent, previous, crossed, noteOnly, hasNoteChange);
  };

  /** 上限を超えている間は送らない。押した値もひとことも残す（切り詰めない）。 */
  const hold = (v: number | null, e: number | null, hasHeldValue = true): void => {
    if (hasHeldValue && (v !== null || e !== null)) {
      heldValueRef.current = true;
      setHeldValue(true);
      setPick({ v, e });
    }
    // ひとことだけが上限を超えた場合は、先に届かなかった値の送り直しを消さない。
    // その値は欄を直して送る間も、離れる確認に残す（review/code.md R28）。
    if (hasHeldValue) setPending((all) => without(all, "day"));
    setNotice({ bad: true, text: m.held(numberText(NOTE_MAX_CHARS)) });
  };

  /** 滞在の行を押す。送る原文の始まり・終わりは `/stays` の区間の値。ひとことは持たない。 */
  const pressStay = (row: StayRow, v: number): void => {
    const at = new Date();
    const built = buildFeeling({ kind: "stay", stay: row.id, start: row.start, end: row.end }, [{ id: "valence", version: 1, value: v }], null, at);
    setStayPicks((p) => ({ ...p, [row.id]: v }));
    const sent: Pending = { key: row.id, built, v, note: "", at, stayRange: m.stayRange(clock(row.start, target), clock(row.end, target)) };
    lastSent.current[row.id] = sent;
    void post(sent, sentNote.current);
  };

  const pressValence = (v: number): void => {
    if (over) return hold(v, curE);
    setPick({ v, e: curE });
    submit(v, curE);
  };
  const pressEnergy = (e: number): void => {
    if (over) return hold(curV, e);
    if (curV === null) {
      // 快–不快が無いうちは元気さだけを送らない（画面の状態だけ変える）
      setPick({ v: null, e });
      return;
    }
    setPick({ v: curV, e });
    submit(curV, e);
  };
  /** 欄を離れたとき・「ひとことを残す」を押したとき。最後に送ったひとことと違うときだけ送る。 */
  const keepNote = (): void => {
    // 上限超過中に押した値は、ひとことを元の文に戻しても保留されたまま。
    // その場合はひとことに差が無くても、欄を離れた操作で値を送る（review/code.md R41）。
    if (norm(note) === norm(lastNote) && !heldValueRef.current) return;
    if (over) return hold(curV, curE, false);
    // 快–不快を押していなければ送らずに持っておき、押したときに一緒に送る
    if (curV === null) return;
    // 値の返事待ちに欄を離れると、この送信も値を含む最新の原文になる。
    // 確認には値も未送信として残す。
    submit(curV, curE, valueInFlightRef.current === 0 && !heldValueRef.current);
  };

  const sectionFace = c.surface1;
  const records = day.records;
  return (
    <main data-testid="feel-view" data-scheme={scheme} data-ready="true" style={pageStyle(c)}>
      {title}
      <p style={{ margin: `0 0 ${SPACE.rowGap}px`, color: tone(c.muted) }}>{m.valenceQuestion}</p>
      <div role="status" data-testid="feel-notice" style={{ minHeight: 0 }}>
        {load.at === "failed" && <p style={{ margin: "0 0 8px" }}>{m.loadFailed}</p>}
        {notice !== null && (
          <p data-testid={notice.bad ? "feel-notice-bad" : "feel-notice-ok"} style={{ margin: "0 0 8px", fontWeight: 600 }}>
            {notice.text}
            {Object.keys(pending).length > 0 && (
              <button
                type="button"
                data-testid="feel-resend"
                {...{ [FOCUS_ATTR]: "" }}
                style={{ ...controlStyle(c), marginLeft: 8 }}
                onMouseDown={keepFocus}
                onClick={() => {
                  setHistoryOpen(false);
                  void (async () => {
                    for (const p of Object.values(pending)) await post(p, sentNote.current);
                  })();
                }}
              >
                {m.resend}
              </button>
            )}
          </p>
        )}
      </div>
      {notice?.why !== undefined && <WhyDetails why={notice.why} />}

      <section style={sectionStyle(c, sectionFace)}>
        <ScaleRow
          group={m.valenceGroup}
          pressed={curV}
          label={(value) => m.valenceButton(signed(value), valenceWord(value))}
          onPress={pressValence}
          withWords
          testid="valence"
        />
        {other !== null && otherValence !== null && (
          <p data-testid="feel-other" style={{ margin: "8px 0 0", color: tone(c.muted) }}>
            {m.otherSide(m.phaseWord[otherPhase] ?? "", `${signed(otherValence)} ${valenceWord(otherValence)}`)}
          </p>
        )}

        <label htmlFor="feel-note" style={{ display: "block", margin: "12px 0 4px", color: tone(c.muted), font: font(TYPE.caption) }}>
          {m.noteLabel}
        </label>
        <textarea
          id="feel-note"
          data-testid="feel-note"
          rows={2}
          value={note}
          placeholder={m.notePlaceholder}
          aria-describedby={over ? "feel-note-over" : undefined}
          {...{ [FOCUS_ATTR]: "" }}
          style={{ ...inputStyle(c), display: "block", width: "100%", margin: 0, resize: "vertical" }}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={keepNote}
        />
        {over && (
          <p
            id="feel-note-over"
            data-testid="feel-note-over"
            role="status"
            style={{ margin: "4px 0 0", padding: "2px 6px", border: `1px dashed ${tone(c.text)}`, borderRadius: 4, fontWeight: 600 }}
          >
            {m.noteOver(numberText(length), numberText(NOTE_MAX_CHARS))}
          </p>
        )}
        <div style={{ textAlign: "right", margin: "4px 0 0" }}>
          <button
            type="button"
            data-testid="feel-keep-note"
            {...{ [FOCUS_ATTR]: "" }}
            style={controlStyle(c)}
            onMouseDown={keepFocus}
            onClick={() => keepNote()}
          >
            {m.keepNote}
          </button>
        </div>

        <span style={{ display: "block", margin: "8px 0 4px", color: tone(c.muted), font: font(TYPE.caption) }}>{m.energyLabel}</span>
        <ScaleRow
          group={m.energyGroup}
          pressed={curE}
          label={(value) => m.energyButton(signed(value))}
          onPress={pressEnergy}
          withWords={false}
          testid="energy"
        />

        {records.length >= 2 && (
          <div style={{ marginTop: 12 }}>
            <button
              type="button"
              data-testid="feel-history-toggle"
              aria-expanded={historyOpen}
              {...{ [FOCUS_ATTR]: "" }}
              style={linkButtonStyle(c)}
              onClick={() => setHistoryOpen((o) => !o)}
            >
              {m.history(records.length)}
            </button>
            {historyOpen && (
              <ul data-testid="feel-history" style={{ margin: "4px 0 0", paddingLeft: 18 }}>
                {records.map((r) => (
                  <li key={r.id} data-testid="feel-history-row">
                    {historyLine(r)}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </section>
      <StayRows target={target} load={stays} picks={stayPicks} onPress={pressStay} />
      <Calendar dates={days} target={target} load={calendar} onPick={goto} />
      <ReminderSetting date={target} />
      {leaveAction !== null && (
        <div
          ref={leaveDialogRef}
          role="alertdialog"
          data-testid="feel-leave-dialog"
          aria-modal="true"
          aria-labelledby="feel-leave-title"
          style={{ marginTop: 16, padding: 12, border: `2px solid ${tone(c.muted)}`, borderRadius: 8, background: tone(c.surface2) }}
        >
          <p id="feel-leave-title" style={{ margin: "0 0 8px", fontWeight: 600 }}>{m.leaveTitle}</p>
          <p style={{ margin: "0 0 12px" }}>{m.leaveDetail(leaveParts)}</p>
          <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap }}>
            <button
              type="button"
              ref={leaveCancelRef}
              data-testid="feel-leave-stay"
              {...{ [FOCUS_ATTR]: "" }}
              style={{ ...controlStyle(c), minWidth: MIN_TARGET_PX, minHeight: MIN_TARGET_PX }}
              onClick={() => setLeaveAction(null)}
              onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); setLeaveAction(null); } }}
            >
              {m.leaveStay}
            </button>
            <button
              type="button"
              ref={leaveDiscardRef}
              data-testid="feel-leave-discard"
              {...{ [FOCUS_ATTR]: "" }}
              style={{ ...controlStyle(c), minWidth: DESTRUCTIVE_TARGET_PX, minHeight: DESTRUCTIVE_TARGET_PX }}
              onClick={() => { const action = leaveAction; setLeaveAction(null); action(); }}
            >
              {m.leaveDiscard}
            </button>
          </div>
        </div>
      )}
    </main>
  );
}
