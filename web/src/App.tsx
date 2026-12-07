// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState } from "react";
import { AchievementPanel } from "./AchievementPanel";
import { CoverageGrid } from "./CoverageGrid";
import { type Achievement, type SourceCoverage } from "./coverage";
import { archiveLastEventLabel, orderCoverageWithArchives } from "./archives";
import { type ArchivesStatus } from "./archives";
import { LatestArchive } from "./LatestArchive";
import { MediaStoragePanel } from "./MediaStoragePanel";
import { type MediaStorage } from "./mediaStorage";
import { sourceNote, type SourcesResponse } from "./sources";
import { msg } from "./messages";
import { FOCUS_ATTR, useFocusRule, useScheme } from "./scheme";
import { linkStyle, pageStyle, titleStyle } from "./surface";
import { DAY_TZ, SCHEMES, SPACE, YEAR_WEEKS } from "./tokens";

/**
 * `Asia/Tokyo` の「今日」（`YYYY-MM-DD`）。**`toISOString()` は UTC の日**なので使わない。
 *
 * `en-CA` は `YYYY-MM-DD` を返すロケール。`timeZone` を渡すのが、環境の設定に依らず
 * 特定のタイムゾーンの日を引く標準の手。
 */
export function todayInTz(now: Date, timeZone: string = DAY_TZ): string {
  return new Intl.DateTimeFormat("en-CA", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(now);
}

/**
 * 1 年ぶん（53 週）を引く。**窓は画面が決める。合否の窓は API が決める**（第 6 回 Q23）。
 *
 * **日は `Asia/Tokyo` で切る**（review/code.md の R10）。UTC で切っていたときは
 * JST の 00:00〜09:00 のあいだ `to` が前日になり、**毎日 9 時間だけ今日が格子から消えた**。
 */
export function yearRange(now: Date): { from: string; to: string } {
  const to = todayInTz(now);
  // 日付の引き算は UTC 正午を起点にする（夏時間もうるう秒も跨がない安全な足場）
  const anchor = new Date(`${to}T12:00:00Z`);
  anchor.setUTCDate(anchor.getUTCDate() - (YEAR_WEEKS * 7 - 1));
  return { from: anchor.toISOString().slice(0, 10), to };
}

/**
 * 書庫のソースの見出しに添える注記（design D12）。
 *
 * **Must の 5 本には渡さない** —— 注記は「取り込み済みの最終日」の話で、
 * 毎日入る収集側には意味が無い。1 件も入っていない書庫のソースは「まだ無い」。
 */
export function archiveAnnotation(
  logicalSource: string,
  archives: Load<ArchivesStatus>,
  now: Date,
): string | undefined {
  if (!logicalSource.startsWith("c03-") || archives.at !== "ok") return undefined;
  const found = archives.value.sources.find((s) => s.logical_source === logicalSource);
  if (found === undefined || found.last_event_on === null) return msg("archive").notYet;
  return archiveLastEventLabel(found.last_event_on, now);
}

/** 名乗りの無い読み出しの利用者（attributes.ts・places.ts と同じ既定）。 */
const NIL_USER = "00000000-0000-0000-0000-000000000000";

/** 読み出しの状態。**「読み込み中」と「データが無い」を分ける**（review/code.md の R19）。 */
type Load<T> = { at: "loading" } | { at: "ok"; value: T } | { at: "failed"; why: string };

/**
 * S-1 稼働状況（ST02）。**ソースごとに格子を分けて縦に積む**（深掘り 第 4 回 Q15）。
 *
 * 開いた直後は各ソースの直近 4〜5 週だけが出る（第 7 回 Q28）。
 */
export function App(): React.ReactElement {
  const m = msg("coverage");
  const common = msg("common");
  // **OS の明暗に追従する**（NFR-17。2026-10-12 まで S-1 はダークしか無かった）
  const scheme = useScheme();
  useFocusRule(scheme);
  const c = SCHEMES[scheme];
  const [sources, setSources] = useState<Load<SourceCoverage[]>>({ at: "loading" });
  const [achievement, setAchievement] = useState<Load<Achievement>>({ at: "loading" });
  const [archives, setArchives] = useState<Load<ArchivesStatus>>({ at: "loading" });
  const [mediaStorage, setMediaStorage] = useState<Load<MediaStorage>>({ at: "loading" });
  // 取り方と間隔（ST13 / D10）。読めなくても格子は出す —— 失敗は「添えない」だけで、画面には出さない
  const [sourceList, setSourceList] = useState<SourcesResponse | null>(null);

  useEffect(() => {
    const { from, to } = yearRange(new Date());
    const get = async (path: string): Promise<unknown> => {
      const res = await fetch(path);
      if (!res.ok) throw new Error(`status_${res.status}`);
      return res.json();
    };
    const why = (e: unknown): string => (e instanceof Error ? e.message : "unknown");
    // **別々に受ける**（review/code.md の R19 / H-2）。`Promise.all` にしていたときは、
    // 達成の取得が落ちると**正常に取れた格子 5 本まで消えた**。
    // この画面の目的は「データが無い」の意味を残すことなので、
    // **取得に失敗したことと、データが無いことを混ぜてはいけない。**
    get(`/api/coverage?from=${from}&to=${to}`)
      .then((v) => setSources({ at: "ok", value: v as SourceCoverage[] }))
      .catch((e: unknown) => setSources({ at: "failed", why: why(e) }));
    get("/api/coverage/achievement")
      .then((v) => setAchievement({ at: "ok", value: v as Achievement }))
      .catch((e: unknown) => setAchievement({ at: "failed", why: why(e) }));
    get("/api/archives/status")
      .then((v) => setArchives({ at: "ok", value: v as ArchivesStatus }))
      .catch((e: unknown) => setArchives({ at: "failed", why: why(e) }));
    get(`/api/media/storage?user_id=${NIL_USER}`)
      .then((v) => {
        // 形が違う応答は「読み出せなかった」にする（無かったことにも、空の欄にもしない）
        const b = v as Partial<MediaStorage> | null;
        // パネルが読む欄は全部確かめる（版がずれて欠けた応答でパネルが落ち、App ごと出なくならない。code.md R32）
        if (
          b === null ||
          typeof b !== "object" ||
          !Array.isArray(b.drives) ||
          !Array.isArray(b.sources) ||
          !("refusing" in b) ||
          (b.refusing !== null && typeof b.refusing !== "object") ||
          typeof b.too_large_videos !== "object" ||
          b.too_large_videos === null ||
          typeof b.too_large_videos.count !== "number" ||
          !Array.isArray(b.too_large_videos.items)
        ) {
          throw new Error("shape");
        }
        setMediaStorage({ at: "ok", value: v as MediaStorage });
      })
      .catch((e: unknown) => setMediaStorage({ at: "failed", why: why(e) }));
    get("/api/sources")
      .then((v) => setSourceList(Array.isArray((v as SourcesResponse).sources) ? (v as SourcesResponse) : null))
      .catch(() => setSourceList(null));
  }, []);

  return (
    // **横スクロールを出さない**（NFR-19 / 完了の判定）。縦長の格子は幅いっぱいに収まる
    <main data-testid="coverage-view" data-scheme={scheme} style={pageStyle(c)}>
      {/* **1 日の一覧への行き先は見出しと同じ行に置く**（ST16 / design D8）。行を増やすと、
          ひとスクロールの勘定（one-scroll.test.tsx）に効く */}
      <header style={{ display: "flex", flexWrap: "wrap", alignItems: "baseline", gap: SPACE.targetGap, marginBottom: SPACE.underTools }}>
        <h1 style={{ ...titleStyle(c), margin: 0, marginRight: "auto" }}>
          {m.title}
        </h1>
        <a
          href="#/day/"
          data-testid="to-day"
          {...{ [FOCUS_ATTR]: "" }}
          style={linkStyle(c)}
        >
          {m.toDay}
        </a>
        {/* **マスタ管理への入口**（ST19 / design D9。ST25 でも残す） */}
        <a
          href="#/master"
          data-testid="to-master"
          {...{ [FOCUS_ATTR]: "" }}
          style={linkStyle(c)}
        >
          {m.toMaster}
        </a>
        {/* **設定への入口**（ST33 / design D13。仮 —— 入口を決め直すのは ST25） */}
        <a
          href="#/settings"
          data-testid="to-settings"
          {...{ [FOCUS_ATTR]: "" }}
          style={linkStyle(c)}
        >
          {m.toSettings}
        </a>
      </header>
      {achievement.at === "loading" && <p data-testid="achievement-loading">{common.loading}</p>}
      {achievement.at === "failed" && (
        <p role="alert" data-testid="achievement-error">
          {m.achievementFailed(achievement.why)}
        </p>
      )}
      {achievement.at === "ok" && <AchievementPanel data={achievement.value} />}
      {/* **格子と別々に受ける**（D12）—— 書庫の読み出しが落ちても格子は消さない */}
      <LatestArchive
        status={archives.at === "ok" ? archives.value : null}
        failed={archives.at === "failed"}
      />
      {sources.at === "loading" && <p data-testid="coverage-loading">{common.loading}</p>}
      {sources.at === "failed" && (
        <p role="alert" data-testid="coverage-error">
          {m.coverageFailed(sources.why)}
        </p>
      )}
      {sources.at === "ok" && sources.value.length === 0 && (
        <p data-testid="coverage-empty">{m.empty}</p>
      )}
      {/* **退役したソースは後ろ**（ST03 の R63）—— Must の 5 本を 1 画面から押し出さない */}
      {sources.at === "ok" &&
        orderCoverageWithArchives(sources.value).map((s) => (
          <CoverageGrid
            key={s.logical_source}
            source={s}
            annotation={archiveAnnotation(s.logical_source, archives, new Date())}
            sourceNote={sourceNote(s.logical_source, sourceList)}
          />
        ))}
      {/* **格子の後ろに置く**（CH30 / D10 の置き場の仮を、予算の正典が上書きする。Ruling は ledger）。
          上に置くと Must の 5 本が押し下がり、ひとスクロールの予算（collection-coverage）を超える。
          **格子と別々に受ける** —— 原本の置き場の読み出しが落ちても格子は消さない */}
      <MediaStoragePanel
        status={mediaStorage.at === "ok" ? mediaStorage.value : null}
        failed={mediaStorage.at === "failed"}
      />
    </main>
  );
}
