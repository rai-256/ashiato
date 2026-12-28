// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 収集の途切れの判定（ST14 / design D1・D3・D4・D8（仮））。**DB を見ない純粋な関数。**
//!
//! 材料は `outage_store::inputs` が SQL で集める。判定の結果を行に焼かない —— 想定間隔を変えたら
//! 判定もそのまま変わるように、問い合わせのたびに引く（ST02 の design D6 と同じ理由）。
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};

/// 途切れの閾値の倍率。**最後に生きていた時刻から想定間隔の 3 倍を超えたら**途切れ（Q2）。
pub const ALERT_GAP_FACTOR: i64 = 3;

/// サーバ自身が生存信号を出すソース（取り込み器）。記録を持たず、取得できる状態の生存信号だけで測る（design D1）。
pub const SERVER_HEARTBEAT_SOURCES: [&str; 1] = ["s01-archive-inbox"];

/// サーバを起こしてから途切れを判定しない間（D5（仮））。携帯が溜めた未送信が届くのを待つ。
pub const OUTAGE_WARMUP: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// 最後に生きていた時刻に数えない記録。`(logical_source, payload->>'kind')` の組（design D4）。
///
/// 格子（`coverage::NON_OBSERVATION_GRID`）の 2 つ ＋ 離席・PC が止まっていた期間・除外の印。
/// どれも「収集が観測した」ではなく、動いていなくても残る記録（PC は時計の測定を 1 時間ごとに残す）。
/// 引き継ぎで名前が変わったら、同じ組を新しい名前にも足す（試験 `st14_inputs_nonobs_registry` が見る）。
pub const NON_OBSERVATION_ALERT: [(&str, &str); 5] = [
    ("c01-app-usage", "gap"),
    ("c02-window", "clock-skew"),
    ("c02-window", "idle"),
    ("c02-window", "powered-off"),
    ("c02-window", "excluded"),
];

/// 判定の種類（design D1）。`Archive` は最後の書庫から日数、それ以外は想定間隔の 3 倍。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Device,
    Archive,
    ServerHeartbeat,
}

impl SourceKind {
    /// 日数を持つ → 書庫、サーバ自身の生存信号のソース → 取り込み器、それ以外 → 端末。
    pub fn of(logical_source: &str, alert_after_days: Option<i32>) -> Self {
        if alert_after_days.is_some() {
            Self::Archive
        } else if SERVER_HEARTBEAT_SOURCES.contains(&logical_source) {
            Self::ServerHeartbeat
        } else {
            Self::Device
        }
    }
}

/// 途切れの判定の材料 1 行（ソースの名前ごと。引き継ぎの鎖はたどらない。design D4）。
/// 真偽値は SQL が引く事実をそのまま持つ（D1）。状態機械にすると判定の分岐が材料の側へ漏れる。
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInput {
    pub logical_source: String,
    pub display_name: String,
    pub expected_gap_sec: i32,
    /// 書庫の通知までの日数（登録簿。`None` なら書庫ではない）
    pub alert_after_days: Option<i32>,
    pub kind: SourceKind,
    /// 登録簿の「判定の対象か」の印（既定は対象）
    pub target: bool,
    /// 出どころが「収集した」の記録を 1 件でも持つか
    pub has_collected: bool,
    /// 出どころが「収集した」ではない（本人が書いた・導出した）記録を 1 件でも持つか
    pub has_non_collected: bool,
    pub retired_on: Option<NaiveDate>,
    /// 引き継ぎの鎖の根から継いだ収集開始日。その日の Asia/Tokyo の 0 時が最後に生きていた時刻の下限（D26（仮））
    pub collection_started_on: Option<NaiveDate>,
    /// いまを覆う意図的な停止があるか（種類を選んで止めた分は `pauses` が持ち、ここには入らない）
    pub stopped_now: bool,
    /// 最後に終わった意図的な停止の終わり（種類を選んで止めた分は `pauses` が持つ）
    pub last_stop_end: Option<DateTime<Utc>>,
    /// 種類を選んで止めた時間（issue #612。重ならない `[始まり, 終わり)`）。途切れの長さから、止めていた分だけを引く
    pub pauses: Vec<crate::pause::Interval>,
    /// 観測の記録の最後の時刻（出来事の時刻。未来のものは受け取った時刻）
    pub last_record_at: Option<DateTime<Utc>>,
    /// 取得できる状態の生存信号の最後の時刻（未来のものは受け取った時刻）
    pub last_capturable_heartbeat_at: Option<DateTime<Utc>>,
    /// 書庫が最後に運ばれた時刻（読み終えた台帳の `coalesce(created_at, discovered_at)`。台帳が無ければ記録の届いた最後の時刻）
    pub last_archive_at: Option<DateTime<Utc>>,
    /// 引き継いだソースの、引き継いだ日（登録簿に行ができた時刻）。最後に生きていた時刻の下限
    pub alive_floor: Option<DateTime<Utc>>,
    /// 発信時刻が最も新しい生存信号（取得できる状態かを問わない）の、最も古い未送信を積んだ時刻（CH35 / D4（仮））。
    /// 発信時刻より後なら発信時刻に切ってある（SQL）。分からない・0 件なら `None`
    pub latest_unsent_oldest_at: Option<DateTime<Utc>>,
}

/// 途切れの理由（CH35 / D1・D5（仮））。両方に当たれば `Stopped`（収集アプリを起こすのが先）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// 最後に生きていた時刻から想定間隔の 3 倍を超えた
    Stopped,
    /// 生きてはいるが、最も古い未送信を積んでから想定間隔の 3 倍を超えて送れていない
    NotSending,
}

impl Reason {
    /// 応答の `reason` の文字列。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::NotSending => "not_sending",
        }
    }
}

/// 途切れとして判定されたソース。`last_alive_at` は `Stopped` なら最後に生きていた時刻、
/// `NotSending` なら最も古い未送信を積んだ時刻（D5（仮）。欄の名前は古い収集アプリのために変えない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outage {
    pub logical_source: String,
    pub display_name: String,
    pub last_alive_at: DateTime<Utc>,
    pub reason: Reason,
}

/// 日の区切りは `coverage::DAY_TZ`（Asia/Tokyo）。夏時間が無いので固定のずれで足りる。
fn day_of(now: DateTime<Utc>) -> NaiveDate {
    let tokyo = FixedOffset::east_opt(9 * 3600).expect("+09:00");
    now.with_timezone(&tokyo).date_naive()
}

/// 収集開始日の Asia/Tokyo の 0 時（D26（仮））。開始日しか無いソースも、ここから数えて途切れを判定する。
fn started_floor(s: &SourceInput) -> Option<DateTime<Utc>> {
    let tokyo = FixedOffset::east_opt(9 * 3600).expect("+09:00");
    s.collection_started_on
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .and_then(|t| t.and_local_timezone(tokyo).single())
        .map(|t| t.with_timezone(&Utc))
}

/// 判定の対象か。**対象の判定（印・出どころ・退役・開始日・いまの停止）を 5 つ全部通ったもの。**
fn is_target(s: &SourceInput, now: DateTime<Utc>) -> bool {
    if !s.target {
        return false;
    }
    // 収集した記録が無く、本人が書いた・導出した記録があるときだけ外す（D3。1 件でも混ざれば外さない）
    if !s.has_collected && s.has_non_collected {
        return false;
    }
    // 退役した日そのものを含む
    if s.retired_on.is_some_and(|r| day_of(now) >= r) {
        return false;
    }
    if s.collection_started_on.is_none() {
        return false;
    }
    !s.stopped_now
}

/// 最後に生きていた時刻。種類ごとの本体（端末は観測の記録と生存信号・書庫は最後の書庫・取り込み器は生存信号）と、
/// 最後に終わった停止の終わり・引き継いだ日・収集開始日の 0 時（D26（仮））のうち遅いもの。
/// 取得できない状態の生存信号は blockers を問わず入らない（D8（仮））。書庫は最後の記録の出来事の時刻で測らない
/// （使わなかった製品を途切れにしない）。
fn last_alive(s: &SourceInput) -> Option<DateTime<Utc>> {
    let body = match s.kind {
        SourceKind::Device => [s.last_record_at, s.last_capturable_heartbeat_at],
        SourceKind::Archive => [s.last_archive_at, None],
        SourceKind::ServerHeartbeat => [s.last_capturable_heartbeat_at, None],
    };
    body.into_iter()
        .chain([s.last_stop_end, s.alive_floor, started_floor(s)])
        .flatten()
        .max()
}

/// 閾値。書庫は登録簿の日数、それ以外は想定間隔の 3 倍。
fn limit_of(s: &SourceInput) -> Duration {
    match (s.kind, s.alert_after_days) {
        (SourceKind::Archive, Some(days)) => Duration::days(i64::from(days)),
        _ => Duration::seconds(i64::from(s.expected_gap_sec) * ALERT_GAP_FACTOR),
    }
}

/// `from` からいままでの長さのうち、種類を選んで止めていなかった分（issue #612）。
///
/// 止めている間は進まないので、**止めている間に新しく鳴る事は無い**。止めているソースを判定から外さない ——
/// 外すと、止める前から途切れていた分が、停止のたびに閉じて開き直し、毎朝鳴る。停止の終わりから数え直さない ——
/// 毎晩止める人では、壊れた収集アプリの途切れがいつまでも閾値に届かず、書庫の「2 か月に 1 回」の知らせも延び続ける。
fn quiet_for(s: &SourceInput, from: DateTime<Utc>, now: DateTime<Utc>) -> Duration {
    now - from - crate::pause::overlap(&s.pauses, from, now)
}

/// 途切れているソースを返す。**「超える」は厳密な `>`**（ちょうど 3 倍は途切れではない）。
pub fn judge(inputs: &[SourceInput], now: DateTime<Utc>) -> Vec<Outage> {
    inputs
        .iter()
        .filter(|s| is_target(s, now))
        .filter_map(|s| {
            let limit = limit_of(s);
            let alive = last_alive(s)?;
            // 止まっているが先（D5（仮））。書庫とサーバのソースは未送信を持たないので当てない（D1）
            let (last_alive_at, reason) = if quiet_for(s, alive, now) > limit {
                (alive, Reason::Stopped)
            } else {
                let unsent = s
                    .latest_unsent_oldest_at
                    .filter(|_| s.kind == SourceKind::Device)
                    .filter(|t| quiet_for(s, *t, now) > limit)?;
                (unsent, Reason::NotSending)
            };
            Some(Outage {
                logical_source: s.logical_source.clone(),
                display_name: s.display_name.clone(),
                last_alive_at,
                reason,
            })
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SIX_HOURS: i32 = 21_600;

    fn now() -> DateTime<Utc> {
        "2026-06-10T12:00:00Z".parse().unwrap()
    }

    fn ago(d: Duration) -> Option<DateTime<Utc>> {
        Some(now() - d)
    }

    /// 対象で、収集を始めていて、何も届いていない位置。開始日は十分に古い（下限が判定に効かない。D26（仮））。
    fn base() -> SourceInput {
        SourceInput {
            logical_source: "c01-location".into(),
            display_name: "位置".into(),
            expected_gap_sec: SIX_HOURS,
            alert_after_days: None,
            kind: SourceKind::Device,
            target: true,
            has_collected: true,
            has_non_collected: false,
            retired_on: None,
            collection_started_on: NaiveDate::from_ymd_opt(2026, 1, 1),
            stopped_now: false,
            pauses: Vec::new(),
            last_stop_end: None,
            last_record_at: None,
            last_capturable_heartbeat_at: None,
            last_archive_at: None,
            alive_floor: None,
            latest_unsent_oldest_at: None,
        }
    }

    fn stale(extra: Duration) -> SourceInput {
        SourceInput {
            last_record_at: ago(Duration::hours(18) + extra),
            ..base()
        }
    }

    fn outage_of(s: SourceInput) -> bool {
        !judge(&[s], now()).is_empty()
    }

    /// 1 時間前の記録・生存信号があって、最も古い未送信が `unsent` 前のウィンドウ（想定間隔 6 時間）。
    fn unsent_window(unsent: Duration) -> SourceInput {
        SourceInput {
            last_record_at: ago(Duration::hours(1)),
            last_capturable_heartbeat_at: ago(Duration::hours(1)),
            latest_unsent_oldest_at: ago(unsent),
            ..base()
        }
    }

    fn reason_of(s: SourceInput) -> Option<Reason> {
        judge(&[s], now()).into_iter().next().map(|o| o.reason)
    }

    // Scenario: 生存信号が新しくても記録が 18 時間を超えて送れていなければ途切れになる
    #[test]
    fn ch35_judge_over_18h_unsent_is_not_sending() {
        let s = unsent_window(Duration::hours(18) + Duration::minutes(1));
        let o = judge(std::slice::from_ref(&s), now());
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].reason, Reason::NotSending);
        // 時刻の欄には最も古い未送信の時刻が入る（D5（仮））
        assert_eq!(Some(o[0].last_alive_at), s.latest_unsent_oldest_at);
    }

    // Scenario: 最も古い未送信が 18 時間ちょうどでは途切れにならない
    #[test]
    fn ch35_judge_exactly_18h_unsent_is_not_outage() {
        assert_eq!(reason_of(unsent_window(Duration::hours(18))), None);
    }

    // Scenario: 未送信が空なら生存信号だけで生きているとする
    #[test]
    fn ch35_judge_empty_unsent_trusts_heartbeat() {
        let s = SourceInput {
            logical_source: "c01-photo".into(),
            last_record_at: ago(Duration::days(10)),
            last_capturable_heartbeat_at: ago(Duration::hours(1)),
            latest_unsent_oldest_at: None,
            ..base()
        };
        assert_eq!(reason_of(s), None);
    }

    // Scenario: 積んだ時刻が発信時刻より後なら発信時刻で数える
    #[test]
    fn ch35_judge_clamped_to_emitted_counts_as_emitted() {
        // 材料の側で発信時刻（19 時間前）に切られた値が入る。判定はその値で `not_sending`
        let s = unsent_window(Duration::hours(19));
        assert_eq!(reason_of(s), Some(Reason::NotSending));
    }

    // Scenario: 止まっていて送れてもいないソースの理由は stopped
    #[test]
    fn ch35_judge_stopped_wins_over_not_sending() {
        let s = SourceInput {
            last_record_at: ago(Duration::hours(19)),
            last_capturable_heartbeat_at: ago(Duration::hours(19)),
            latest_unsent_oldest_at: ago(Duration::days(3)),
            ..base()
        };
        let o = judge(&[s], now());
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].reason, Reason::Stopped);
        assert_eq!(Some(o[0].last_alive_at), ago(Duration::hours(19)));
    }

    // Scenario: 対象外のソースは送れていなくても途切れにならない
    #[test]
    fn ch35_judge_untargeted_unsent_is_not_outage() {
        let s = SourceInput {
            target: false,
            ..unsent_window(Duration::days(5))
        };
        assert_eq!(reason_of(s), None);
    }

    #[test]
    fn ch35_judge_archive_and_server_sources_ignore_unsent() {
        let archive = SourceInput {
            kind: SourceKind::Archive,
            alert_after_days: Some(30),
            last_archive_at: ago(Duration::days(1)),
            latest_unsent_oldest_at: ago(Duration::days(5)),
            ..base()
        };
        assert_eq!(reason_of(archive), None);
        let server = SourceInput {
            kind: SourceKind::ServerHeartbeat,
            last_capturable_heartbeat_at: ago(Duration::hours(1)),
            latest_unsent_oldest_at: ago(Duration::days(5)),
            ..base()
        };
        assert_eq!(reason_of(server), None);
    }

    #[test]
    fn st14_judge_constants_are_pinned() {
        assert_eq!(ALERT_GAP_FACTOR, 3);
        assert_eq!(NON_OBSERVATION_ALERT.len(), 5);
        for pair in [
            ("c01-app-usage", "gap"),
            ("c02-window", "clock-skew"),
            ("c02-window", "idle"),
            ("c02-window", "powered-off"),
            ("c02-window", "excluded"),
        ] {
            assert!(NON_OBSERVATION_ALERT.contains(&pair), "{pair:?}");
        }
    }

    // Scenario: 新しく登録したソースは判定の対象になる
    #[test]
    fn st14_judge_new_source_is_target() {
        // 印を指定しない登録の既定は「対象」。記録が届いた後に 3 倍を超えれば途切れ
        assert!(outage_of(stale(Duration::minutes(1))));
    }

    // Scenario: 対象外の印のソースは途切れにならない
    #[test]
    fn st14_judge_untargeted_mark_is_never_outage() {
        let s = SourceInput {
            target: false,
            ..stale(Duration::days(30))
        };
        assert!(!outage_of(s));
    }

    // Scenario: 本人が書いた記録のソースは印が無くても途切れにならない
    #[test]
    fn st14_judge_authored_only_source_is_never_outage() {
        let s = SourceInput {
            has_collected: false,
            has_non_collected: true,
            ..stale(Duration::days(30))
        };
        assert!(!outage_of(s));
    }

    // Scenario: 収集した記録と本人が書いた記録が混ざったソースは判定の対象のまま
    #[test]
    fn st14_judge_mixed_origin_source_stays_target() {
        let s = SourceInput {
            has_collected: true,
            has_non_collected: true,
            ..stale(Duration::minutes(1))
        };
        assert!(outage_of(s));
    }

    // Scenario: 導出した記録のソースは途切れにならない
    #[test]
    fn st14_judge_derived_only_source_is_never_outage() {
        // 導出も「収集した」ではない記録。出どころの分類は authored と同じ側
        let s = SourceInput {
            has_collected: false,
            has_non_collected: true,
            ..stale(Duration::days(2))
        };
        assert!(!outage_of(s));
    }

    // Scenario: 引き継いだソースは届く前から判定の対象になる
    #[test]
    fn st14_judge_successor_is_target_before_anything_arrives() {
        // 記録も生存信号も無く、引き継いだ日（下限）から 3 倍を超えた
        let late = SourceInput {
            has_collected: false,
            alive_floor: ago(Duration::hours(18) + Duration::minutes(1)),
            ..base()
        };
        let out = judge(std::slice::from_ref(&late), now());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].last_alive_at, late.alive_floor.unwrap());
        // 名前を分けた直後は鳴らない
        let fresh = SourceInput {
            alive_floor: ago(Duration::hours(1)),
            ..late
        };
        assert!(!outage_of(fresh));
    }

    // Scenario: 退役した日からは途切れにならない
    #[test]
    fn st14_judge_retired_day_is_excluded() {
        let day = NaiveDate::from_ymd_opt(2026, 6, 10);
        // 退役した日そのもの（now は 2026-06-10 21:00 JST）
        assert!(!outage_of(SourceInput {
            retired_on: day,
            ..stale(Duration::days(1))
        }));
        // 前日に退役していても外れ、翌日に退役するならまだ判定される
        assert!(!outage_of(SourceInput {
            retired_on: NaiveDate::from_ymd_opt(2026, 6, 9),
            ..stale(Duration::days(1))
        }));
        assert!(outage_of(SourceInput {
            retired_on: NaiveDate::from_ymd_opt(2026, 6, 11),
            ..stale(Duration::days(1))
        }));
    }

    // Scenario: 収集を始めていないソースは途切れにならない
    #[test]
    fn st14_judge_not_started_source_is_never_outage() {
        assert!(!outage_of(SourceInput {
            collection_started_on: None,
            ..stale(Duration::days(30))
        }));
    }

    // 開始日はあるが、記録も取得できる状態の生存信号も 1 つも無い（最初から権限の無い写真・取れない状態の生存信号だけの PC）。
    // 収集開始日の Asia/Tokyo の 0 時を最後に生きていた時刻の下限にして、そこから 3 倍を超えれば途切れ（D26（仮）/ review/code.md R1）
    #[test]
    fn st14_judge_started_day_is_alive_floor() {
        let s = SourceInput {
            collection_started_on: NaiveDate::from_ymd_opt(2026, 6, 9),
            ..base()
        };
        let out = judge(std::slice::from_ref(&s), now());
        assert_eq!(out.len(), 1, "開始日しか無いソースが判定から外れた");
        // 2026-06-09 00:00 +09:00 = 2026-06-08T15:00:00Z
        let floor: DateTime<Utc> = "2026-06-08T15:00:00Z".parse().unwrap();
        assert_eq!(out[0].last_alive_at, floor);
        // 開始日の 0 時から 3 倍（18 時間）ちょうどでは鳴らず、1 秒超えれば鳴る
        let started_today = SourceInput {
            collection_started_on: NaiveDate::from_ymd_opt(2026, 6, 10),
            ..base()
        };
        let midnight: DateTime<Utc> = "2026-06-09T15:00:00Z".parse().unwrap();
        let at = midnight + Duration::hours(18);
        assert!(judge(std::slice::from_ref(&started_today), at).is_empty());
        assert_eq!(
            judge(
                std::slice::from_ref(&started_today),
                at + Duration::seconds(1)
            )
            .len(),
            1
        );
        // 下限なので、それより新しい材料があればそちらを使う
        let alive = SourceInput {
            last_record_at: ago(Duration::hours(1)),
            ..s
        };
        assert!(!outage_of(alive));
    }

    // Scenario: 停止している間は途切れにならない
    #[test]
    fn st14_judge_stopped_now_is_never_outage() {
        assert!(!outage_of(SourceInput {
            stopped_now: true,
            ..stale(Duration::days(30))
        }));
    }

    // Scenario: 位置の記録が 18 時間を超えて来ないと途切れになる
    #[test]
    fn st14_judge_location_over_18h_is_outage() {
        let out = judge(&[stale(Duration::minutes(1))], now());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].logical_source, "c01-location");
        assert_eq!(
            out[0].last_alive_at,
            now() - Duration::hours(18) - Duration::minutes(1)
        );
    }

    // Scenario: 18 時間ちょうどでは途切れにならない
    #[test]
    fn st14_judge_exactly_18h_is_not_outage() {
        assert!(!outage_of(stale(Duration::zero())));
        // 1 秒でも超えれば途切れ（厳密な >）
        assert!(outage_of(stale(Duration::seconds(1))));
    }

    // Scenario: 取得できる状態の生存信号があれば記録が無くても途切れにならない
    #[test]
    fn st14_judge_capturable_heartbeat_keeps_source_alive() {
        let s = SourceInput {
            logical_source: "c01-photo".into(),
            last_record_at: ago(Duration::days(10)),
            last_capturable_heartbeat_at: ago(Duration::hours(1)),
            ..base()
        };
        assert!(!outage_of(s));
    }

    // Scenario: 取れない状態の生存信号だけが届き続けると途切れになる
    #[test]
    fn st14_judge_uncapturable_heartbeats_do_not_keep_alive() {
        // 取れない状態の生存信号は材料に入らない（SourceInput は取れる側の最後だけを持つ）。
        // 最後の記録と取れる側の生存信号が 19 時間前なら、blockers が何であっても途切れ
        let s = SourceInput {
            last_record_at: ago(Duration::hours(19)),
            last_capturable_heartbeat_at: ago(Duration::hours(19)),
            ..base()
        };
        let out = judge(&[s], now());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].last_alive_at, now() - Duration::hours(19));
    }

    // 種類を選んで止める前の形の停止（`note` の無い行）は、終わった時刻から数え直す
    #[test]
    fn st14_judge_counts_again_from_stop_end() {
        let s = SourceInput {
            last_record_at: ago(Duration::days(3)),
            last_stop_end: ago(Duration::hours(2)),
            ..base()
        };
        assert!(!outage_of(s));
        // 停止が終わってから 3 倍を超えれば、また途切れ
        let later = SourceInput {
            last_record_at: ago(Duration::days(3)),
            last_stop_end: ago(Duration::hours(19)),
            ..base()
        };
        assert!(outage_of(later));
    }

    // Scenario: PC を閉じていた時間も経過に数える
    #[test]
    fn st14_judge_powered_off_time_counts_as_elapsed() {
        // 閉じていた期間の記録（powered-off）は材料に入らない。最後の記録と生存信号が 19 時間前なら途切れ
        let s = SourceInput {
            logical_source: "c02-window".into(),
            last_record_at: ago(Duration::hours(19)),
            last_capturable_heartbeat_at: ago(Duration::hours(19)),
            ..base()
        };
        assert!(outage_of(s));
    }

    // Scenario: 想定間隔を変えると判定も変わる
    #[test]
    fn st14_judge_changing_expected_gap_changes_verdict() {
        let two_days = SourceInput {
            expected_gap_sec: 86_400,
            last_record_at: ago(Duration::days(2)),
            ..base()
        };
        assert!(!outage_of(two_days.clone()));
        assert!(outage_of(SourceInput {
            expected_gap_sec: SIX_HOURS,
            ..two_days
        }));
    }

    #[test]
    fn st14_judge_picks_the_latest_alive_time() {
        let s = SourceInput {
            last_record_at: ago(Duration::hours(30)),
            last_capturable_heartbeat_at: ago(Duration::hours(25)),
            last_stop_end: ago(Duration::hours(40)),
            ..base()
        };
        assert_eq!(last_alive(&s), ago(Duration::hours(25)));
    }

    fn archive(last: Option<Duration>) -> SourceInput {
        SourceInput {
            logical_source: "c03-youtube-watch".into(),
            display_name: "視聴履歴".into(),
            expected_gap_sec: 5_184_000,
            alert_after_days: Some(75),
            kind: SourceKind::Archive,
            last_archive_at: last.and_then(ago),
            ..base()
        }
    }

    #[test]
    fn st14_judge_kind_is_decided_by_days_then_server_heartbeat_name() {
        assert_eq!(SourceKind::of("c03-x", Some(75)), SourceKind::Archive);
        assert_eq!(
            SourceKind::of("s01-archive-inbox", None),
            SourceKind::ServerHeartbeat
        );
        assert_eq!(SourceKind::of("c01-location", None), SourceKind::Device);
    }

    // Scenario: 最後の書庫から 75 日を過ぎると書庫のソースが途切れになる
    #[test]
    fn st14_judge_archive_over_75_days_is_outage() {
        let over = Duration::days(75) + Duration::hours(1);
        assert!(outage_of(archive(Some(over))));
        // ちょうど 75 日は途切れではない（厳密な >）
        assert!(!outage_of(archive(Some(Duration::days(75)))));
    }

    // Scenario: 2 か月ごとの書き出しでは書庫のソースは途切れにならない
    #[test]
    fn st14_judge_archive_every_two_months_is_not_outage() {
        assert!(!outage_of(archive(Some(Duration::days(60)))));
    }

    // Scenario: 使わなかった製品は途切れにならない
    #[test]
    fn st14_judge_archive_unused_product_is_not_outage() {
        let s = SourceInput {
            last_record_at: ago(Duration::days(70)),
            ..archive(Some(Duration::days(5)))
        };
        assert!(!outage_of(s));
        // 記録の時刻が新しくても、書庫が 75 日を過ぎていれば途切れ（書庫は最後の書庫だけで測る）
        let s = SourceInput {
            last_record_at: ago(Duration::days(1)),
            ..archive(Some(Duration::days(76)))
        };
        assert!(outage_of(s));
    }

    // Scenario: 取り込み器は生存信号から 3 日で途切れになる
    #[test]
    fn st14_judge_archive_inbox_over_3_days_from_heartbeat_is_outage() {
        let inbox = |ago_d: Duration| SourceInput {
            logical_source: "s01-archive-inbox".into(),
            expected_gap_sec: 86_400,
            kind: SourceKind::ServerHeartbeat,
            has_collected: false,
            last_capturable_heartbeat_at: ago(ago_d),
            ..base()
        };
        assert!(outage_of(inbox(Duration::days(3) + Duration::minutes(1))));
        assert!(!outage_of(inbox(Duration::days(3))));
        assert!(!outage_of(inbox(Duration::hours(1))));
    }
}
