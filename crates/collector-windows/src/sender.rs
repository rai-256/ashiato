// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 未送信をまとめて送る（`docs/collector-contract.md` §送る形）。
//!
//! **`accepted` だけを見て取り除く**（tasks 8.2）。`duplicate` は行が増えていない
//! ことしか言っておらず、断られた理由は `error` にある。
//!
//! **一部の失敗で全部やり直さない** —— 1 件の恒久的な失敗が後続を永久に止めるため。
//! 取り込み口は冪等なので、成功したものを再送しても行は増えない（FR-22）。
use std::collections::{HashMap, HashSet};

use crate::contract::Outboxable;
use crate::outbox::Outbox;
use crate::telemetry;

/// 1 回に載せる件数（C-01 と同じ）。切らないと、長い停止のあと 1 回の POST が
/// 読み取り上限を超え、**1 件も取り除けないまま永久に繰り返す**。
pub const MAX_BATCH: usize = 200;

/// サーバの `/ingest` が受け付ける本文の上限（バイト）。`docs/contracts/ingest-limits.json` と同じ値（CH34 D3）。
pub const INGEST_BODY_LIMIT_BYTES: usize = 2_097_152;

/// 1 回に載せる本文の上限（バイト）。サーバの上限の半分（CH34 D2）。
/// 測るのは実際に送る本文（`[`・`]`・`,` を含む UTF-8 のバイト数）。
pub const BATCH_BODY_LIMIT_BYTES: usize = INGEST_BODY_LIMIT_BYTES / 2;

/// 束のバイト数の上限の下限（CH34 D5）。どの要求にも 413 を返す送り先で、上限が 1 件ずつまで落ちないように。
pub const BATCH_BODY_FLOOR_BYTES: usize = 65_536;

/// 413 の側の送らない印を付けてから送り直すまでの秒数（24 時間。CH34 D17（仮））。
pub const RETRY_413_AFTER_SEC: u64 = 24 * 60 * 60;

/// 1 件だけの束の 413 が同じ 1 件で続けて何回になったら送らない印を付けるか（CH34 D15）。
const SINGLE_413_LIMIT: u32 = 3;

/// 時計（UNIX 秒）。試験が 24 時間を進められるように、`Sender` に注入できる（CH34 D17（仮））。
#[derive(Clone)]
struct Clock(std::sync::Arc<dyn Fn() -> u64 + Send + Sync>);

impl Clock {
    fn system() -> Self {
        Self(std::sync::Arc::new(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        }))
    }

    fn now(&self) -> u64 {
        (self.0)()
    }
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Clock")
    }
}

/// 取り込み口の応答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// 状態符号。200 = 1 件以上を受け付けた / 400 = 1 件も受け付けなかった
    pub status: u16,
    pub body: String,
    pub headers: std::collections::BTreeMap<String, String>,
}

/// 1 回の POST。**到達できなければ `Err`** —— 網の失敗と、サーバが返した応答は別物。
pub trait Transport: std::fmt::Debug {
    /// `path` は `/ingest` か `/heartbeat`。`contract_version` は要求の見出し
    /// `Ashiato-Contract-Version` に載せる、その回に載せた行の版の最大（ST50 / design D9）。
    fn post(&self, path: &str, body: &str, contract_version: u32) -> anyhow::Result<Reply>;

    /// `path` は `/contract`（S-01 が受け付ける版を訊く。design D18（仮））。
    fn get(&self, path: &str) -> anyhow::Result<Reply>;
}

/// `GET /contract` の答え（design D11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractAnswer {
    /// S-01 が受け付ける版 A
    Version(u32),
    /// 口が無い（404）。受け付けないものとして扱い、すぐ更新を促す
    NoEndpoint,
    /// 200 だが読めない（本文が JSON でない・版が無い・正の整数でない）。送らずに残し、続いたら促す（D22）
    Unreadable,
    /// 到達できない・時間切れ・401・403・5xx・そのほか。更新が原因ではないので止まった状態にしない
    Transient,
}

/// 確かめの返事を「版 A / 受け付けない / 一時的な失敗」に読む（design D11）。
pub fn read_contract_answer(reply: &anyhow::Result<Reply>) -> ContractAnswer {
    let Ok(reply) = reply else {
        return ContractAnswer::Transient;
    };
    match reply.status {
        404 => ContractAnswer::NoEndpoint,
        200 => serde_json::from_str::<serde_json::Value>(&reply.body)
            .ok()
            .and_then(|v| v.get("contract_version")?.as_u64())
            .filter(|n| *n >= 1)
            .and_then(|n| u32::try_from(n).ok())
            .map_or(ContractAnswer::Unreadable, ContractAnswer::Version),
        _ => ContractAnswer::Transient,
    }
}

/// `Version` と読めた契約の応答からだけ系統を読む。古い応答は正式版扱い。
pub fn read_contract_channel(
    reply: &anyhow::Result<Reply>,
) -> Option<ashiato_build_stamp::Channel> {
    let Ok(reply) = reply else {
        return None;
    };
    if !matches!(
        read_contract_answer(&Ok(reply.clone())),
        ContractAnswer::Version(_)
    ) {
        return None;
    }
    reply
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Ashiato-Channel"))
        .and_then(|(_, value)| match value.trim() {
            "dev" => Some(ashiato_build_stamp::Channel::Dev),
            "official" => Some(ashiato_build_stamp::Channel::Official),
            "" => Some(ashiato_build_stamp::Channel::Official),
            _ => None,
        })
        .or(Some(ashiato_build_stamp::Channel::Official))
}

/// 直前の `flush` が見た版の事情（design D9 の（a）（c）（d））。
// 設計の D9 の理由が（a）〜（e）と別々の事実なので、状態を持つ型にまとめず 1 つずつ持つ
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SendOutcome {
    /// 1 回送った（要求を出した）
    pub posted: bool,
    /// 版 > A の行が未送信にある（a）
    pub ahead: bool,
    /// 426 で断られた（c）
    pub refused: bool,
    /// `unknown_field` か `contract_unsupported` で断られた行が、まだ未送信に残っている（d）。
    /// **その回に断られたかでなく、残っているかで立てる** —— 断られた行を飛ばして新しい行が受け付けられた回に
    /// 待ちを抜けると、通知が消えて次の契機で出直す（final review R2）
    pub rejected_by_version: bool,
    /// HTTP 応答の状態符号。接続できなかった場合は `None`。
    pub response_status: Option<u16>,
    /// 応答を読んだうえで受け付けられなかった（1 件ごとに断られた・読めない応答）。送れない通知の理由「サーバに断られています」の元（CH35 D6）
    pub rejected: bool,
    /// 送らない印の付いた記録 1 件だけを 24 時間後に送り直した要求だった。ほかの記録が送れるかを示さない（CH35 D6・D17）
    pub held_retry_only: bool,
}

/// 1 件ごとの結果（送った順に並ぶ。**位置で対応づける**）。
///
/// `id` は断られたときも null になるので、**対応づけに使わない**。
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ItemResult {
    /// 受理された（＝未送信から取り除いてよい）
    pub accepted: bool,
    /// 断った理由の種別
    #[serde(default)]
    pub error: Option<String>,
    /// S-01 が振った識別子。**受理なのに null なのは、止めた時間の物なので入れなかった時だけ**（issue #612）。
    /// 欄そのものが無い答えは、入ったものとして読む
    #[serde(default = "has_id")]
    pub id: Option<serde::de::IgnoredAny>,
}

fn has_id() -> Option<serde::de::IgnoredAny> {
    Some(serde::de::IgnoredAny)
}

/// 送った件数と受け付けられた件数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flushed {
    /// 送った件数
    pub sent: usize,
    /// 受理された件数
    pub accepted: usize,
}

/// 未送信を送る係。**断られた分を先頭に居座らせない**ために覚えておく。
#[derive(Debug)]
pub struct Sender {
    path: &'static str,
    skipped: HashSet<uuid::Uuid>,
    /// 契約の版で断られた（`unknown_field` / `contract_unsupported`）まま未送信に残っている行（final review R2）。
    /// `skipped` にも入る。止まっている間も 1 契機に 1 件だけ当たり直し、受け付けられたら全部の印を外す
    version_rejected: HashSet<uuid::Uuid>,
    /// 送らない行（行の識別子 → 理由と、その 1 件だけの束の本文のバイト数）。メモリだけに持ち、`skipped` とは別（CH34 D6）。
    /// 1 件だけの束で 413 になった行と、1 件で `INGEST_BODY_LIMIT_BYTES` を超える行。
    /// `retry_all` と `clear_skipped` では消さない。起動し直すと消える（前者は再び送る）
    too_large: HashMap<uuid::Uuid, (HeldReason, usize)>,
    /// 1 件だけの束が 413 になった記録と、その通算の回数（D15・D16（仮））。印が付くか受理されるまで、
    /// 次の契機も同じ 1 件だけを送る。413 以外の応答・届かない回では変えず、1 件ごとの結果で断られたら消す。メモリだけ
    single_413: Option<(uuid::Uuid, u32)>,
    clock: Clock,
    /// 直前の 413 で断られた束（件数・バイト数）。次の束を半分にするために、次の 1 回だけ使う（D5）
    refused: Option<(usize, usize)>,
    /// この送り手の束のバイトの上限。2 件以上の束が 413 になるたびに縮み、起動し直すまで戻らない（D5）
    byte_limit: usize,
    last: SendOutcome,
}

/// 送らない印を付けた理由（CH34 D6・D7）。携帯の `HELD_413` / `HELD_OVER_LIMIT` と同じ 2 種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldReason {
    /// 1 件だけの束で続けて 3 回 413 になった（D6 の (a)・D15）。値は印を付けた（または 413 で送り直して印を残した）時刻（UNIX 秒）。
    /// 24 時間経ったら 1 件だけで送り直す（D17（仮））
    Refused413(u64),
    /// 1 件で `INGEST_BODY_LIMIT_BYTES` を超えるので送らない（D6 の (b)）
    OverLimit,
}

/// 送らない行の読み口（CH34 D6）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Withheld {
    /// 送らない行の件数
    pub count: usize,
    /// 送らない行を 1 件ずつ送るときの本文（`[` と `]` を含む）のバイト数の合計。携帯の台帳のバイト数と同じ定義
    pub bytes: usize,
    /// そのうち、1 件で `INGEST_BODY_LIMIT_BYTES` を超えるために送らない行の件数（残りは 413 で断られた行）
    pub over_limit: usize,
    /// 送らない行の識別子（昇順）
    pub ids: Vec<uuid::Uuid>,
}

impl Sender {
    /// 記録を送る係（`/ingest`）。
    pub fn ingest() -> Self {
        Self {
            path: "/ingest",
            skipped: HashSet::new(),
            version_rejected: HashSet::new(),
            too_large: HashMap::new(),
            single_413: None,
            clock: Clock::system(),
            refused: None,
            byte_limit: BATCH_BODY_LIMIT_BYTES,
            last: SendOutcome::default(),
        }
    }

    /// 生存信号を送る係（`/heartbeat`）。
    pub fn heartbeat() -> Self {
        Self {
            path: "/heartbeat",
            skipped: HashSet::new(),
            version_rejected: HashSet::new(),
            too_large: HashMap::new(),
            single_413: None,
            clock: Clock::system(),
            refused: None,
            byte_limit: BATCH_BODY_LIMIT_BYTES,
            last: SendOutcome::default(),
        }
    }

    /// 時計を差し替える（試験で 24 時間を進める。既定は今の時刻）。
    #[must_use]
    pub fn with_clock(mut self, now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        self.clock = Clock(std::sync::Arc::new(now));
        self
    }

    /// 直前の `flush` が見た版の事情。
    pub fn last_outcome(&self) -> SendOutcome {
        self.last
    }

    /// 送らない行の件数・バイト数・識別子（未送信に残っているものだけ）。
    pub fn too_large(&self) -> Withheld {
        let mut ids: Vec<uuid::Uuid> = self.too_large.keys().copied().collect();
        ids.sort();
        Withheld {
            count: ids.len(),
            bytes: self.too_large.values().map(|(_, b)| b).sum(),
            over_limit: self
                .too_large
                .values()
                .filter(|(r, _)| *r == HeldReason::OverLimit)
                .count(),
            ids,
        }
    }

    /// 「飛ばす」印を捨てる。止まった状態を抜けた契機で呼ぶ（design D14）。
    pub fn clear_skipped(&mut self) {
        self.skipped.clear();
    }

    /// 1 回送る。**受理された分だけを未送信から取り除く。**
    ///
    /// `accepted_version` は S-01 が受け付ける版 A。**版 ≤ A の行だけ**を送り、見出しには載せた行の最大を入れる。
    /// 版 > A の行は捨ても飛ばしもしない（design D9）。`None`（答えが読めない契機）は何も送らない。
    pub fn flush<T: Outboxable>(
        &mut self,
        outbox: &mut Outbox<T>,
        transport: &dyn Transport,
        accepted_version: Option<u32>,
        log: &mut dyn FnMut(String),
    ) -> anyhow::Result<Flushed> {
        self.flush_noting(outbox, transport, accepted_version, log, &mut |_| Ok(()))
    }

    /// [`Self::flush`] と同じに送り、**S-01 が入れなかった行**（止めた時間の物。受理で `id` が null）を、
    /// 未送信から取り除く前に `not_stored` へ渡す。控えられなければ取り除かない（次の契機でもう一度送る）。
    pub fn flush_noting<T: Outboxable>(
        &mut self,
        outbox: &mut Outbox<T>,
        transport: &dyn Transport,
        accepted_version: Option<u32>,
        log: &mut dyn FnMut(String),
        not_stored: &mut dyn FnMut(Vec<&T>) -> anyhow::Result<()>,
    ) -> anyhow::Result<Flushed> {
        self.last = SendOutcome::default();
        let pending: Vec<T> = outbox.snapshot().to_vec();
        // 版で断られた行のうち、もう未送信に無いもの（取り除いた・上限で手放した）は忘れる
        let pending_ids: HashSet<uuid::Uuid> = pending.iter().map(Outboxable::id).collect();
        self.version_rejected.retain(|id| pending_ids.contains(id));
        self.too_large.retain(|id, _| pending_ids.contains(id));
        self.last.rejected_by_version = !self.version_rejected.is_empty();
        let Some(a) = accepted_version else {
            return Ok(Flushed {
                sent: 0,
                accepted: 0,
            });
        };
        self.last.ahead = pending.iter().any(|i| i.contract_version() > a);
        let eligible: Vec<&T> = pending
            .iter()
            .filter(|i| i.contract_version() <= a && !self.too_large.contains_key(&i.id()))
            .collect();
        let fresh: Vec<&T> = eligible
            .iter()
            .copied()
            .filter(|i| !self.skipped.contains(&i.id()))
            .collect();
        // その契機の要求がその 1 件だけになる記録（D15・D16（仮）・D17（仮））:
        // 1 件だけの束が 413 になって数えている途中の記録、なければ 413 の印から 24 時間経った記録
        let now = self.clock.now();
        // 数を消すのは未送信から無くなったときだけ（版 A が一時的に下がって `eligible` から外れても保つ。携帯と同じ。
        // review/code.md R32）
        if self
            .single_413
            .is_some_and(|(id, _)| !pending_ids.contains(&id))
        {
            self.single_413 = None;
        }
        let counting = self
            .single_413
            .and_then(|(id, _)| eligible.iter().copied().find(|i| i.id() == id));
        let retrying = if counting.is_some() {
            None
        } else {
            pending
                .iter()
                .filter(|i| i.contract_version() <= a)
                .filter(|i| {
                    matches!(
                        self.too_large.get(&i.id()),
                        // 時計が印の時刻より前に戻っていたら、経ったとみなす（戻った幅だけ送り直しが遅れないように。
                        // 1 件の要求が早まるだけで何も失わない。review/code.md R24）
                        Some((HeldReason::Refused413(at), _))
                            if at.saturating_add(RETRY_413_AFTER_SEC) <= now || *at > now
                    )
                })
                .min_by_key(|i| i.id())
        };
        let forced: Option<&T> = counting.or(retrying);
        // 全部が「断られた分」なら、もう一度だけ当たり直す（サーバ側の一時的な事情かもしれない）
        let retry_all = forced.is_none() && fresh.is_empty() && !eligible.is_empty();
        if retry_all {
            self.skipped.clear();
        }
        // 版で断られて飛ばしている行を、1 契機に 1 件だけ当たり直す（final review R2）。止まっている間は
        // 待ちを抜けないので、抜けた契機で印を捨てる（D14）だけでは S-01 を更新しても当たり直す契機が来ない
        // 束の上限に収まる最初の行を選ぶ（収まらない行で枠を塞がない。CH34 D2）
        // 直前に 413 で断られていたら、次の束は半分にする。当たり直しは足さない（足すと半分でなくなる。D5）
        let halving = if forced.is_some() { None } else { self.refused };
        let mut probe: Option<(&T, usize)> = None;
        if !retry_all && halving.is_none() && forced.is_none() {
            for i in eligible.iter().copied() {
                if self.version_rejected.contains(&i.id()) && self.skipped.contains(&i.id()) {
                    let l = serde_json::to_string(i)?.len();
                    if l + 2 <= self.byte_limit {
                        probe = Some((i, l));
                        break;
                    }
                }
            }
        }
        let mut candidates: Vec<&T> = match forced {
            Some(f) => vec![f],
            None if retry_all => eligible,
            None => fresh,
        };
        // 後回しにするもの（履歴）は、そうでないものの後ろへ。どちらの中でも積んだ順のまま（R69）
        candidates.sort_by_key(|i| i.sends_late());
        // 件数（200）とバイト数（束の上限）の両方で、先頭から切る（CH34 D2）。
        // 1 件ずつ直列化した長さを足して決め、選んだ行だけで本文を 1 回組む（測った本文と送る本文を同じにする）
        let reserved = probe.map_or(0, |(_, l)| l + 1);
        let (count_cap, byte_cap) = match halving {
            _ if forced.is_some() => (1, usize::MAX),
            Some((n, b)) => (MAX_BATCH.min((n / 2).max(1)), self.byte_limit.min(b / 2)),
            None => (MAX_BATCH, self.byte_limit),
        };
        let room = count_cap - usize::from(probe.is_some());
        let mut batch: Vec<&T> = Vec::new();
        // `[` と `]` の 2 バイト、行どうしの `,` は 2 件目から
        let mut bytes = 2 + reserved;
        for c in candidates {
            if batch.len() >= room {
                break;
            }
            let len = serde_json::to_string(c)?.len();
            if len + 2 > INGEST_BODY_LIMIT_BYTES {
                // 1 件だけでも取り込み口の上限を超える。送らずに残す（捨てない・切り詰めない。D6）
                self.too_large
                    .insert(c.id(), (HeldReason::OverLimit, len + 2));
                continue;
            }
            let add = len + usize::from(!batch.is_empty());
            if !batch.is_empty() && bytes + add > byte_cap {
                break;
            }
            if batch.is_empty() && bytes + len > byte_cap {
                // 先頭の 1 件だけで束の上限を超える。その 1 件だけの束にする（当たり直しの行も載せない）。
                // 413 の次の半分の規則の下でも同じ（先頭が断られた束の半分を超えても、その 1 件だけを送る。
                // 飛ばすと半分に収まる行が無いときに半分の規則が解けない。design D14）
                batch.push(c);
                bytes = usize::MAX;
                break;
            }
            batch.push(c);
            bytes += add;
        }
        if bytes != usize::MAX {
            batch.extend(probe.map(|(p, _)| p));
        }
        if batch.is_empty() {
            return Ok(Flushed {
                sent: 0,
                accepted: 0,
            });
        }
        let header_version = batch
            .iter()
            .map(|i| i.contract_version())
            .max()
            .unwrap_or(a);

        let body = serde_json::to_string(&batch)?;
        self.last.posted = true;
        self.last.held_retry_only = retrying.is_some();
        let reply = match transport.post(self.path, &body, header_version) {
            // 半分の規則は、応答が来た次の 1 回だけで役目を終える（413 ならこの後で立て直す）。
            // 網の失敗では消さない —— 消すと、断られた束と同じ大きさの束を次に送りうる（携帯と同じ。review/code.md R15）
            Ok(r) => {
                if let Some(f) = retrying {
                    // 送り直しに応答が来た: 受理なら後で取り除かれ、そうでなければ印を残して 24 時間を数え直す（D17（仮））
                    if let Some((HeldReason::Refused413(at), _)) = self.too_large.get_mut(&f.id()) {
                        *at = now;
                    }
                } else {
                    self.refused = None;
                }
                r
            }
            Err(e) => {
                // **一時的な失敗。未送信はそのまま残す**（FR-10）
                log(telemetry::line(
                    "send_failed",
                    Some(batch.len()),
                    None,
                    Some(telemetry::error_kind(&e)),
                ));
                return Ok(Flushed {
                    sent: batch.len(),
                    accepted: 0,
                });
            }
        };
        self.last.response_status = Some(reply.status);

        // **426 は何も取り除かない**（捨てない側。飛ばす印も付けない。design D4・D17）
        if reply.status == 426 {
            self.last.refused = true;
            log(telemetry::line(
                "send_contract_unsupported",
                Some(batch.len()),
                None,
                Some("426"),
            ));
            return Ok(Flushed {
                sent: batch.len(),
                accepted: 0,
            });
        }

        // **413 は何も取り除かず、その契機を終える**（要求は 1 つだけ。D5）。応答は読まない
        if reply.status == 413 {
            log(format!(
                "{} bytes={}",
                telemetry::line("send_too_large", Some(batch.len()), None, Some("413")),
                body.len()
            ));
            if let [only] = batch.as_slice() {
                // 1 件だけの束の 413。上限は縮めず、半分の規則も当てない。送り直し（印の記録）なら、印は残して時刻だけ
                // 数え直した（上）。そうでなければ、同じ 1 件の 413 を通算で数え、続けて 3 回で大きさに依らず送らない印を
                // 付ける。3 回に届くまでは印を付けず、次の契機も同じ 1 件だけを送る（D15・D16（仮））
                if retrying.is_none() {
                    let id = only.id();
                    let n = match self.single_413 {
                        Some((c, n)) if c == id => n + 1,
                        _ => 1,
                    };
                    if n >= SINGLE_413_LIMIT {
                        self.too_large
                            .insert(id, (HeldReason::Refused413(now), body.len()));
                        self.single_413 = None;
                    } else {
                        self.single_413 = Some((id, n));
                    }
                }
            } else {
                self.refused = Some((batch.len(), body.len()));
                self.byte_limit =
                    BATCH_BODY_FLOOR_BYTES.max(BATCH_BODY_LIMIT_BYTES.min(body.len() / 2));
            }
            return Ok(Flushed {
                sent: batch.len(),
                accepted: 0,
            });
        }

        let results: Vec<ItemResult> = match serde_json::from_str::<Vec<ItemResult>>(&reply.body) {
            // **件数が合わない応答は読まない**（R21）。位置で対応づけるので、
            // ずれたまま読むと断られた 1 件を「受理」として取り除いてしまう
            Ok(r) if r.len() == batch.len() => r,
            _ => {
                // 契約から外れた応答。**何も取り除かない**（取り除くと消える）
                self.last.rejected = true;
                let kind = match reply.status {
                    401 | 403 => "send_unauthorized",
                    _ => "send_reply_unreadable",
                };
                log(telemetry::line(
                    kind,
                    Some(batch.len()),
                    None,
                    Some(&reply.status.to_string()),
                ));
                return Ok(Flushed {
                    sent: batch.len(),
                    accepted: 0,
                });
            }
        };

        let mut remove = Vec::new();
        let mut released = false;
        for (item, res) in batch.iter().zip(results.iter()) {
            if res.accepted {
                remove.push(item.id());
                // 版で断られた行が受け付けられた = S-01 が更新された。残りの印も外して次の契機で送る
                released |= self.version_rejected.remove(&item.id());
            } else {
                // **捨てない。** 生存信号は「動いていた」の証拠で、記録は取り直せない。
                // 先頭に居座らせないために飛ばすだけにする（ST02 の review R18 / H-1）
                self.skipped.insert(item.id());
                self.last.rejected = true;
                // 1 件ごとの結果で断られたら、413 の数は消す（D16（仮））
                if self.single_413.is_some_and(|(id, _)| id == item.id()) {
                    self.single_413 = None;
                }
                if matches!(
                    res.error.as_deref(),
                    Some("unknown_field" | "contract_unsupported")
                ) {
                    self.version_rejected.insert(item.id());
                } else {
                    self.version_rejected.remove(&item.id());
                }
                log(telemetry::line(
                    "send_rejected",
                    Some(1),
                    None,
                    res.error.as_deref(),
                ));
            }
        }
        let accepted = remove.len();
        not_stored(
            batch
                .iter()
                .zip(&results)
                .filter(|(_, res)| res.accepted && res.id.is_none())
                .map(|(item, _)| *item)
                .collect(),
        )?;
        outbox.remove(&remove)?;
        // 取り除いた分は覚えておく必要が無い（覚えたままにすると単調に増える。R30）
        let still: std::collections::HashSet<uuid::Uuid> =
            outbox.snapshot().iter().map(|i| i.id()).collect();
        self.skipped.retain(|id| still.contains(id));
        self.too_large.retain(|id, _| still.contains(id));
        if self.single_413.is_some_and(|(id, _)| !still.contains(&id)) {
            self.single_413 = None;
        }
        if released {
            for id in self.version_rejected.drain() {
                self.skipped.remove(&id);
            }
        }
        self.version_rejected.retain(|id| still.contains(id));
        self.last.rejected_by_version = !self.version_rejected.is_empty();
        log(telemetry::line("sent", Some(accepted), None, None));
        Ok(Flushed {
            sent: batch.len(),
            accepted,
        })
    }
}

/// 接続を張るまでの上限（R22）。
pub const CONNECT_TIMEOUT_SEC: u64 = 10;
/// 1 回の要求全体の上限（R22）。**見回りの輪の中で呼ぶので、無期限に待たない** ——
/// 待っている間は前景を 1 度も観測できず、2 分を超えると眠っていたことにされる。
pub const REQUEST_TIMEOUT_SEC: u64 = 30;
/// 止める時間の問い合わせの打ち切り。見回りの 1 回で契約・記録・生存信号の待ちと重なっても、
/// 「眠っていた」と読む長さ（[`crate::runtime::SUSPEND_GAP_SEC`]）に届かせない。
pub const PAUSES_TIMEOUT_SEC: u64 = 10;

/// 状態符号を「失敗」にしない `ureq` の係。**400 の本文を読むため**（R22）——
/// 既定のままだと 400 で本文ごと捨てられ、1 件ごとの理由が読めず、
/// 断られた同じ 200 件を永久に送り直す。
pub fn agent() -> ureq::Agent {
    crate::tls::agent_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(std::time::Duration::from_secs(CONNECT_TIMEOUT_SEC)))
        .timeout_global(Some(std::time::Duration::from_secs(REQUEST_TIMEOUT_SEC)))
        .build()
        .new_agent()
}

/// 実際に HTTP を叩く係。送り先は `http://` でも `https://` でもよい（Tailscale の HTTPS 越しなど）。
/// HTTPS の証明書は OS の根で確かめる（[`crate::tls`]）。
pub struct HttpTransport {
    base_url: std::cell::RefCell<String>,
    token: std::cell::RefCell<String>,
    agent: ureq::Agent,
}

/// **合言葉を出さない**（R11）。`{:?}` 1 つで PERM-8 の合言葉がログに落ちる。
impl std::fmt::Debug for HttpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpTransport")
            .field("base_url", &self.base_url.borrow())
            .field("token", &"***")
            .finish()
    }
}

impl HttpTransport {
    /// 接続先と合言葉。
    pub fn new(base_url: &str, token: &str) -> Self {
        Self {
            base_url: std::cell::RefCell::new(base_url.trim_end_matches('/').to_string()),
            token: std::cell::RefCell::new(token.to_string()),
            agent: agent(),
        }
    }

    pub fn reload(&self, base_url: &str, token: &str) {
        *self.base_url.borrow_mut() = base_url.trim_end_matches('/').to_string();
        *self.token.borrow_mut() = token.to_string();
    }
}

impl Transport for HttpTransport {
    fn post(&self, path: &str, body: &str, contract_version: u32) -> anyhow::Result<Reply> {
        let url = format!("{}{path}", self.base_url.borrow());
        let mut res = self
            .agent
            .post(&url)
            .header("authorization", &format!("Bearer {}", self.token.borrow()))
            .header("ashiato-contract-version", &contract_version.to_string())
            .header("content-type", "application/json")
            .send(body)
            // 網の失敗。**例外の文言は外へ出さない**（本文が混ざることがある）
            .map_err(|e| anyhow::anyhow!("post failed: {}", e))?;
        let status = res.status().as_u16();
        // **400 も本文を読む**（1 件ごとの結果がそこにある）
        let body = res.body_mut().read_to_string().unwrap_or_default();
        Ok(Reply {
            status,
            body,
            headers: std::collections::BTreeMap::new(),
        })
    }

    fn get(&self, path: &str) -> anyhow::Result<Reply> {
        let url = format!("{}{path}", self.base_url.borrow());
        let mut req = self
            .agent
            .get(&url)
            .header("authorization", &format!("Bearer {}", self.token.borrow()));
        if path.starts_with("/pauses") {
            // 見回りの中で聞くので短く諦める（残してある答えのまま続けられる）
            req = req
                .config()
                .timeout_global(Some(std::time::Duration::from_secs(PAUSES_TIMEOUT_SEC)))
                .build();
        }
        let mut res = req
            .call()
            .map_err(|e| anyhow::anyhow!("get failed: {}", e))?;
        let status = res.status().as_u16();
        let body = res.body_mut().read_to_string().unwrap_or_default();
        let headers = res
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
            .collect();
        Ok(Reply {
            status,
            body,
            headers,
        })
    }
}

/// 途切れの問い合わせの打ち切り。**通知の遅れは収集を止めない**ので短い（design D11）。
pub const OUTAGE_QUERY_TIMEOUT_SEC: u64 = 10;

/// `GET /outages?device_id=&user_id=`（ST14 / design D6・D29（仮））。届かない・読めないは `Unreachable`。
/// 利用者を付けないとサーバは既定の利用者で判定する（review/code.md R13）。
pub struct HttpOutageQuery {
    /// 送り先を読み直したら差し替える（review/code.md R9）
    base_url: std::sync::RwLock<String>,
    token: std::sync::RwLock<String>,
    user_id: uuid::Uuid,
    agent: ureq::Agent,
}

/// **合言葉を出さない**（R11）。
impl std::fmt::Debug for HttpOutageQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpOutageQuery")
            .field("base_url", &self.base_url())
            .field("token", &"***")
            .field("user_id", &self.user_id)
            .finish()
    }
}

impl HttpOutageQuery {
    pub fn new(base_url: &str, token: &str, user_id: uuid::Uuid) -> Self {
        let agent = crate::tls::agent_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(
                OUTAGE_QUERY_TIMEOUT_SEC,
            )))
            .build()
            .new_agent();
        Self {
            base_url: std::sync::RwLock::new(base_url.trim_end_matches('/').to_string()),
            token: std::sync::RwLock::new(token.to_string()),
            user_id,
            agent,
        }
    }

    /// 設定を保存し直したら、次の問い合わせから新しい送り先と資格情報を使う（D11。review/code.md R9）。
    /// 外からは [`reload_queries`] で、サーバの異常の問い合わせと一緒に読み直す（CH39 review/code.md R9・R10）。
    pub(crate) fn reload(&self, base_url: &str, token: &str) {
        *self
            .base_url
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            base_url.trim_end_matches('/').to_string();
        *self
            .token
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = token.to_string();
    }

    /// いま問い合わせる先（試験が読み直しを確かめる）。
    pub fn base_url(&self) -> String {
        self.base_url
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn bearer(&self) -> String {
        format!(
            "Bearer {}",
            self.token
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        )
    }
}

impl crate::outage_notice::OutageQuery for HttpOutageQuery {
    fn fetch(&self, device_id: &str) -> crate::outage_notice::OutageResult {
        let sent = self
            .agent
            .get(&format!("{}/outages", self.base_url()))
            .query("device_id", device_id)
            .query("user_id", self.user_id.to_string())
            .header("authorization", &self.bearer())
            .call();
        let Ok(mut res) = sent else {
            return crate::outage_notice::OutageResult::Unreachable;
        };
        let status = res.status().as_u16();
        let body = res.body_mut().read_to_string().unwrap_or_default();
        crate::outage_notice::parse_reply(&Reply {
            status,
            body,
            headers: std::collections::BTreeMap::new(),
        })
    }
}

/// サーバのバックアップ異常の問い合わせ（CH39）。200 以外は到達不能として扱う。
pub struct HttpServerAlertQuery {
    base_url: std::sync::RwLock<String>,
    token: std::sync::RwLock<String>,
    user_id: uuid::Uuid,
    agent: ureq::Agent,
}

impl std::fmt::Debug for HttpServerAlertQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpServerAlertQuery")
            .field("base_url", &self.base_url())
            .field("token", &"***")
            .field("user_id", &self.user_id)
            .finish()
    }
}

impl HttpServerAlertQuery {
    pub fn new(base_url: &str, token: &str, user_id: uuid::Uuid) -> Self {
        let agent = crate::tls::agent_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(10)))
            .build()
            .new_agent();
        Self {
            base_url: std::sync::RwLock::new(base_url.trim_end_matches('/').to_owned()),
            token: std::sync::RwLock::new(token.to_owned()),
            user_id,
            agent,
        }
    }
    /// 外からは [`reload_queries`] で読み直す（途切れの問い合わせだけを読み直して、こちらを忘れないため）。
    pub(crate) fn reload(&self, base_url: &str, token: &str) {
        *self
            .base_url
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            base_url.trim_end_matches('/').to_owned();
        *self
            .token
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = token.to_owned();
    }
    pub fn base_url(&self) -> String {
        self.base_url
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// 設定の読み直しで、サーバへの問い合わせ（途切れ・サーバの異常）をまとめて新しい送り先と合言葉へ向ける。
/// 片方だけを読み直すと、もう片方が前の送り先へ前の合言葉を送り続ける（CH39 review/code.md R9・R10）。
/// 個々の `reload` は crate の外に出さず、`main` はここだけを呼ぶ。
pub fn reload_queries(
    outage: &HttpOutageQuery,
    server_alert: &HttpServerAlertQuery,
    base_url: &str,
    token: &str,
) {
    outage.reload(base_url, token);
    server_alert.reload(base_url, token);
}

impl crate::server_alert_notice::ServerAlertQuery for HttpServerAlertQuery {
    fn fetch(&self, device_id: &str) -> crate::server_alert_notice::ServerAlertResult {
        let token = self
            .token
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let sent = self
            .agent
            .get(&format!("{}/server-alerts", self.base_url()))
            .query("device_id", device_id)
            .query("user_id", self.user_id.to_string())
            .header("authorization", &format!("Bearer {token}"))
            .call();
        let Ok(mut response) = sent else {
            return crate::server_alert_notice::ServerAlertResult::Unreachable;
        };
        crate::server_alert_notice::parse_reply(&Reply {
            status: response.status().as_u16(),
            body: response.body_mut().read_to_string().unwrap_or_default(),
            headers: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::contract::{IngestRequest, RecordKind, WindowPayload};
    use std::cell::RefCell;

    /// 設定を読み直したら、途切れの問い合わせも新しい送り先と資格情報を使う（review/code.md R9）。
    #[test]
    fn st56_outage_query_follows_reloaded_destination() {
        let query = HttpOutageQuery::new("https://a.example/api", "token-a", uuid::Uuid::nil());
        query.reload("https://b.example/api/", "token-for-test-0123456789");
        assert_eq!(query.base_url(), "https://b.example/api");
        assert_eq!(query.bearer(), "Bearer token-for-test-0123456789");
        assert!(!format!("{query:?}").contains("token-for-test-0123456789"));
    }

    /// 設定を読み直したら、サーバの異常の問い合わせも途切れの問い合わせと一緒に新しい送り先と合言葉を使う
    /// （CH39 review/code.md R9・R10）。
    #[test]
    fn ch39_pc_poll_server_alert_query_follows_reloaded_destination() {
        let outage = HttpOutageQuery::new("https://a.example/api", "token-a", uuid::Uuid::nil());
        let alerts =
            HttpServerAlertQuery::new("https://a.example/api", "token-a", uuid::Uuid::nil());
        reload_queries(
            &outage,
            &alerts,
            "https://b.example/api/",
            "token-for-test-0123456789",
        );
        assert_eq!(outage.base_url(), "https://b.example/api");
        assert_eq!(alerts.base_url(), "https://b.example/api");
        assert_eq!(
            *alerts.token.read().unwrap(),
            "token-for-test-0123456789".to_owned()
        );
        assert!(!format!("{alerts:?}").contains("token-for-test-0123456789"));
    }

    /// 試験の最後まで `TempDir` を持つ（落ちても消える）。
    fn tmp_path() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-send-")
            .tempdir()
            .unwrap();
        let path = tmp.path().join("outbox.jsonl");
        (tmp, path)
    }

    thread_local! {
        /// 試験の置き場。試験の最後（スレッドの終わり）まで持ち、落ちても消える
        static DIRS: RefCell<Vec<tempfile::TempDir>> = const { RefCell::new(Vec::new()) };
    }

    fn kept_tmp_path() -> std::path::PathBuf {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("outbox.jsonl");
        DIRS.with(|d| d.borrow_mut().push(dir));
        path
    }

    fn req(n: u32) -> IngestRequest {
        let at = chrono::DateTime::parse_from_rfc3339("2026-09-13T00:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
            + chrono::Duration::seconds(n as i64);
        let mut p = WindowPayload::new(RecordKind::Foreground, at);
        p.app_name = Some(format!("app-{n}"));
        IngestRequest::of(
            &p,
            uuid::Uuid::nil(),
            "dev-1",
            at,
            &crate::config::Zone {
                id: "Asia/Tokyo".into(),
                offset_min: 540,
            },
        )
        .unwrap()
    }

    /// 応答を決め打ちする偽の取り込み口。**受け取った本文も覚える。**
    #[derive(Debug, Default)]
    struct FakeTransport {
        /// `None` = 到達できない
        replies: RefCell<Vec<Option<Reply>>>,
        seen: RefCell<Vec<String>>,
        /// 見出しに載せた版
        versions: RefCell<Vec<u32>>,
        /// `GET /contract` の返事（`None` = 到達できない）。空なら 404
        contract: RefCell<Vec<Option<Reply>>>,
    }

    impl FakeTransport {
        fn with(replies: Vec<Option<Reply>>) -> Self {
            Self {
                replies: RefCell::new(replies),
                seen: RefCell::new(Vec::new()),
                versions: RefCell::new(Vec::new()),
                contract: RefCell::new(Vec::new()),
            }
        }
    }

    impl Transport for FakeTransport {
        fn post(&self, _path: &str, body: &str, version: u32) -> anyhow::Result<Reply> {
            self.seen.borrow_mut().push(body.to_string());
            self.versions.borrow_mut().push(version);
            let mut r = self.replies.borrow_mut();
            let next = if r.is_empty() { None } else { r.remove(0) };
            match next {
                Some(reply) => Ok(reply),
                None => Err(anyhow::anyhow!("到達できない")),
            }
        }

        fn get(&self, _path: &str) -> anyhow::Result<Reply> {
            let mut r = self.contract.borrow_mut();
            if r.is_empty() {
                return Ok(Reply {
                    status: 404,
                    body: String::new(),
                    headers: Default::default(),
                });
            }
            match r.remove(0) {
                Some(reply) => Ok(reply),
                None => Err(anyhow::anyhow!("到達できない")),
            }
        }
    }

    fn version_reply(v: u32) -> Option<Reply> {
        Some(Reply {
            status: 200,
            body: format!(r#"{{"contract_version":{v}}}"#),
            headers: Default::default(),
        })
    }

    fn at_version(n: u32, v: u32) -> IngestRequest {
        let mut r = req(n);
        r.contract_version = v;
        r
    }

    fn app_names(body: &str) -> Vec<String> {
        let sent: Vec<serde_json::Value> = serde_json::from_str(body).unwrap();
        sent.iter()
            .map(|i| i["payload"]["app_name"].as_str().unwrap().to_string())
            .collect()
    }

    fn ok_reply(accepted: &[bool]) -> Option<Reply> {
        let items: Vec<serde_json::Value> = accepted
            .iter()
            .map(|a| {
                serde_json::json!({"id": null, "duplicate": false, "accepted": a,
                                   "error": if *a { serde_json::Value::Null }
                                            else { serde_json::json!("unknown_source") }})
            })
            .collect();
        Some(Reply {
            status: 200,
            body: serde_json::to_string(&items).unwrap(),
            headers: Default::default(),
        })
    }

    /// 契約の版を読めた答えの見出し `Ashiato-Channel` から系統を読む（D14（仮））。
    #[test]
    fn st54_channel_reads_contract_header() {
        let mut headers = std::collections::BTreeMap::new();
        headers.insert("Ashiato-Channel".to_string(), "dev".to_string());
        let reply = Ok(Reply {
            status: 200,
            body: r#"{"contract_version":1}"#.to_string(),
            headers,
        });
        assert_eq!(
            read_contract_channel(&reply),
            Some(ashiato_build_stamp::Channel::Dev)
        );
    }

    /// 本人が止めていた時間の記録は、サーバが入れずに「受理」で返す（issue #612）。未送信に残さず、送り続けない。
    #[test]
    fn paused_records_leave_the_outbox() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        o.add(req(2)).unwrap();
        let reply = Reply {
            status: 200,
            body: r#"[{"id":null,"duplicate":false,"accepted":true,"error":null},
                      {"id":"00000000-0000-0000-0000-000000000002","duplicate":false,"accepted":true,"error":null}]"#
                .into(),
            headers: Default::default(),
        };
        let t = FakeTransport::with(vec![Some(reply)]);
        let mut s = Sender::ingest();
        s.flush(&mut o, &t, Some(1), &mut |_| {}).unwrap();
        assert!(o.snapshot().is_empty());
    }

    /// **受理された分だけを取り除く**（tasks 8.2）。
    #[test]
    fn outbox_uses_accepted_only() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        o.add(req(2)).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[true, false])]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(
            f,
            Flushed {
                sent: 2,
                accepted: 1
            }
        );
        assert_eq!(o.len(), 1, "断られた 1 件が捨てられている");
        assert_eq!(o.snapshot()[0].payload["app_name"], "app-2");
    }

    /// **到達できない間の記録が後から届く**（FR-10 / design D3）。
    ///
    /// Scenario: 到達できない間の記録が後から届く
    #[test]
    fn outbox_survives_outage() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path.clone()).unwrap();
        let mut s = Sender::ingest();
        let mut log = |_: String| {};

        // 取り込み口が止まっている間に 2 件生まれる
        o.add(req(1)).unwrap();
        o.add(req(2)).unwrap();
        let down = FakeTransport::with(vec![None]);
        s.flush(&mut o, &down, Some(1), &mut log).unwrap();
        assert_eq!(o.len(), 2, "到達できないことを理由に捨てている");

        // 起動をまたいでも残る（プロセスが立て直されても消えない）
        drop(o);
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        assert_eq!(o.len(), 2);

        // 戻ったら送られる
        let up = FakeTransport::with(vec![ok_reply(&[true, true])]);
        let f = s.flush(&mut o, &up, Some(1), &mut log).unwrap();
        assert_eq!(f.accepted, 2);
        assert!(o.is_empty());
        let sent: Vec<serde_json::Value> =
            serde_json::from_str(&up.seen.borrow()[0]).expect("送った本文");
        assert_eq!(sent.len(), 2, "止まっている間の分が送られていない");
    }

    /// 断られた 1 件が**後続を永久に止めない**（ST02 の review R18 / H-1 と同型）。
    #[test]
    fn rejected_item_does_not_block_the_rest() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[false]), ok_reply(&[true])]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(o.len(), 1);

        // 新しい 1 件が積まれたら、そちらが先に送られる
        o.add(req(2)).unwrap();
        s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        let second: Vec<serde_json::Value> =
            serde_json::from_str(&t.seen.borrow()[1]).expect("2 回目の本文");
        assert_eq!(second.len(), 1);
        assert_eq!(second[0]["payload"]["app_name"], "app-2");
    }

    /// 契約から外れた応答では**何も取り除かない**（取り除くと消える）。
    #[test]
    fn unreadable_reply_removes_nothing() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        let t = FakeTransport::with(vec![Some(Reply {
            status: 500,
            body: "<html>".into(),
            headers: Default::default(),
        })]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(f.accepted, 0);
        assert_eq!(o.len(), 1);
    }

    /// **件数の合わない応答では何も取り除かない**（R21）。
    #[test]
    fn mismatched_reply_length_removes_nothing() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        o.add(req(2)).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[true])]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(f.accepted, 0);
        assert_eq!(o.len(), 2, "ずれた応答で取り除いた");
    }

    /// 断られた分**だけ**が残ったら、次の契機で当たり直す（I5）。
    #[test]
    fn rejected_only_backlog_is_retried() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[false]), ok_reply(&[true])]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(f.sent, 1, "断られた分しか無いのに当たり直さない");
        assert!(o.is_empty());
    }

    /// **1 回に載せる件数を切る**（I9）。
    #[test]
    fn batch_is_capped() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for n in 0..(MAX_BATCH as u32 + 50) {
            o.add(req(n)).unwrap();
        }
        let accepted = vec![true; MAX_BATCH];
        let t = FakeTransport::with(vec![ok_reply(&accepted)]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(f.sent, MAX_BATCH);
        assert_eq!(o.len(), 50);
    }

    // ---- CH34: 束を件数とバイト数の両方で切る ----

    /// 本文の大きさを決めた行（`app_name` を `filler` で埋める）。
    fn sized_req(n: u32, filler: &str, count: usize) -> IngestRequest {
        let mut r = req(n);
        r.payload["app_name"] = serde_json::json!(format!("app-{n}-{}", filler.repeat(count)));
        r
    }

    /// 全部受理する応答を、送られた本文の件数に合わせて返す偽の送り先。
    #[derive(Debug)]
    struct AcceptAll {
        seen: RefCell<Vec<String>>,
    }

    impl Transport for AcceptAll {
        fn post(&self, _path: &str, body: &str, _version: u32) -> anyhow::Result<Reply> {
            self.seen.borrow_mut().push(body.to_string());
            let n = serde_json::from_str::<Vec<serde_json::Value>>(body)?.len();
            Ok(ok_reply(&vec![true; n]).unwrap())
        }

        fn get(&self, _path: &str) -> anyhow::Result<Reply> {
            anyhow::bail!("使わない")
        }
    }

    fn drain(
        sender: &mut Sender,
        o: &mut Outbox<IngestRequest>,
        t: &AcceptAll,
    ) -> Vec<(usize, usize)> {
        let mut log = |_: String| {};
        let mut steps = Vec::new();
        while !o.is_empty() && steps.len() < 20 {
            let before = o.len();
            let f = sender.flush(o, t, Some(1), &mut log).unwrap();
            assert_eq!(before - o.len(), f.accepted);
            steps.push((f.sent, f.accepted));
        }
        steps
    }

    // Scenario: 大きな記録が並んでも、1 回に送る本文は束の上限以下である
    #[test]
    fn ch34_batch_large_rows_stay_under_limit() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for n in 0..7 {
            o.add(sized_req(n, "x", 340_000)).unwrap();
        }
        for n in 7..12 {
            o.add(req(n)).unwrap();
        }
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let steps = drain(&mut Sender::ingest(), &mut o, &t);
        assert!(o.is_empty());
        assert!(steps.len() >= 3, "{steps:?}");
        assert_eq!(steps.iter().map(|s| s.1).sum::<usize>(), 12);
        for body in t.seen.borrow().iter() {
            assert!(body.len() <= BATCH_BODY_LIMIT_BYTES, "{}", body.len());
        }
    }

    // Scenario: 前の版が積んだ「消えた」記録は区切り直さない
    #[test]
    fn ch34_vanished_old_sized_unsent_record_is_sent_whole() {
        use crate::history::{contract::Visit, fetch::VanishedVisit, locate::Browser};
        let items: Vec<VanishedVisit> = (0..1000)
            .map(|i| VanishedVisit {
                external_id: format!("v1:visit:{i:064x}"),
                age_days: 3,
                foreign: false,
                table_recreated: false,
                profile_gone: false,
            })
            .collect();
        let at = chrono::Utc::now();
        let visit = Visit::vanished(Browser::Chrome, "Default", at, items).unwrap();
        let old = IngestRequest::of_visit(
            &visit,
            uuid::Uuid::nil(),
            "dev-1",
            at,
            &crate::config::Zone {
                id: "Asia/Tokyo".into(),
                offset_min: 540,
            },
        )
        .unwrap();
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(old).unwrap();
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let steps = drain(&mut Sender::ingest(), &mut o, &t);
        assert_eq!(steps, vec![(1, 1)]);
        assert!(o.is_empty(), "受け付けられたのに未送信に残った");
        let seen = t.seen.borrow();
        let sent: Vec<serde_json::Value> = serde_json::from_str(&seen[0]).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(
            sent[0]["payload"]["vanished"].as_array().unwrap().len(),
            1000
        );
    }

    // Scenario: 多バイトの文字を含む記録は、文字数でなくバイト数で測る
    #[test]
    fn ch34_batch_multibyte_is_measured_in_bytes() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        // 1 件 = 約 90,000 文字（JSON のまま 270 KB 超）。10 件は文字数で約 90 万 < 1,048,576、バイトでは約 2.7 MB
        for n in 0..10 {
            o.add(sized_req(n, "題", 90_000)).unwrap();
        }
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let steps = drain(&mut Sender::ingest(), &mut o, &t);
        assert!(o.is_empty());
        assert!(steps.len() >= 3, "{steps:?}");
        let seen = t.seen.borrow();
        assert!(seen
            .iter()
            .any(|b| b.chars().count() <= BATCH_BODY_LIMIT_BYTES
                && b.len() > BATCH_BODY_LIMIT_BYTES / 2));
        for body in seen.iter() {
            assert!(body.len() <= BATCH_BODY_LIMIT_BYTES, "{}", body.len());
        }
    }

    // Scenario: 束の上限を超える 1 件は、その 1 件だけで送る
    #[test]
    fn ch34_batch_oversize_head_goes_alone() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(sized_req(0, "x", 1_500_000)).unwrap();
        for n in 1..4 {
            o.add(req(n)).unwrap();
        }
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert!(t.seen.borrow()[0].len() > BATCH_BODY_LIMIT_BYTES);
        assert!(t.seen.borrow()[0].len() <= INGEST_BODY_LIMIT_BYTES);
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!((f.sent, f.accepted), (3, 3));
        assert!(o.is_empty());
    }

    // Scenario: 本文が小さければ、今どおり 1 回に 200 件まで送る
    #[test]
    fn ch34_batch_small_rows_still_200() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for n in 0..500 {
            o.add(sized_req(n, "x", 1_000)).unwrap();
        }
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let f = Sender::ingest()
            .flush(&mut o, &t, Some(1), &mut |_: String| {})
            .unwrap();
        assert_eq!((f.sent, f.accepted), (MAX_BATCH, MAX_BATCH));
        assert!(t.seen.borrow()[0].len() <= BATCH_BODY_LIMIT_BYTES);
    }

    // Scenario: 生存信号も、本文が束の上限以下になるように切って送る
    #[test]
    fn ch34_batch_heartbeat_sender_is_cut_too() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for n in 0..7 {
            o.add(sized_req(n, "x", 340_000)).unwrap();
        }
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let steps = drain(&mut Sender::heartbeat(), &mut o, &t);
        assert!(o.is_empty());
        assert!(steps.len() >= 3, "{steps:?}");
        for body in t.seen.borrow().iter() {
            assert!(body.len() <= BATCH_BODY_LIMIT_BYTES);
        }
    }

    /// 送る本文は、足し上げて測った長さと同じ（組み直して差が出ない）。
    #[test]
    fn ch34_batch_body_equals_measured_sum() {
        let rows: Vec<IngestRequest> = (0..3).map(|n| sized_req(n, "題", 100)).collect();
        let sum: usize = rows
            .iter()
            .map(|r| serde_json::to_string(r).unwrap().len())
            .sum();
        let refs: Vec<&IngestRequest> = rows.iter().collect();
        assert_eq!(serde_json::to_string(&refs).unwrap().len(), sum + 2 + 2);
    }

    /// 共有の材料の値と、この crate の定数が同じ（ずれたら落ちる。CH34 D3）。
    #[test]
    fn ch34_batch_limits_match_shared_material() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/contracts/ingest-limits.json");
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(v["ingest_body_limit_bytes"], INGEST_BODY_LIMIT_BYTES as u64);
        assert_eq!(v["batch_body_limit_bytes"], BATCH_BODY_LIMIT_BYTES as u64);
    }

    /// 版で断られて飛ばしている行を 1 件作る（`rows` を 1 件ずつ送って断らせる）。
    fn reject_by_version(s: &mut Sender, o: &mut Outbox<IngestRequest>, count: usize) {
        let t = FakeTransport::with(
            (0..count)
                .map(|_| item_replies(&[Some("unknown_field")]))
                .collect(),
        );
        for _ in 0..count {
            s.flush(o, &t, Some(1), &mut |_: String| {}).unwrap();
        }
        assert_eq!(s.version_rejected.len(), count);
    }

    fn sent_names(body: &str) -> Vec<String> {
        let v: Vec<serde_json::Value> = serde_json::from_str(body).unwrap();
        v.iter()
            .map(|i| {
                i["payload"]["app_name"]
                    .as_str()
                    .unwrap()
                    .chars()
                    .take(5)
                    .collect()
            })
            .collect()
    }

    /// 束の上限より大きい当たり直しの行は、枠を塞がない。収まる次の行が当たり直される（CH34 F1）。
    #[test]
    fn ch34_batch_probe_skips_rows_too_big_for_the_batch() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(sized_req(0, "x", 1_200_000)).unwrap();
        o.add(sized_req(1, "x", 100)).unwrap();
        let mut s = Sender::ingest();
        reject_by_version(&mut s, &mut o, 2);
        o.add(sized_req(2, "x", 100)).unwrap();
        let t = FakeTransport::with(vec![item_replies(&[None, Some("unknown_field")])]);
        s.flush(&mut o, &t, Some(1), &mut |_: String| {}).unwrap();
        let body = t.seen.borrow()[0].clone();
        assert_eq!(
            sent_names(&body),
            ["app-2", "app-1"],
            "収まる行が当たり直されていない"
        );
        assert!(body.len() <= BATCH_BODY_LIMIT_BYTES);
    }

    /// 当たり直しの行の分を差し引いて切る。束は上限以下で、当たり直しの行は末尾に載る（CH34 F2）。
    #[test]
    fn ch34_batch_probe_bytes_are_reserved() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(sized_req(0, "x", 400_000)).unwrap();
        let mut s = Sender::ingest();
        reject_by_version(&mut s, &mut o, 1);
        for n in 1..4 {
            o.add(sized_req(n, "x", 300_000)).unwrap();
        }
        let t = FakeTransport::with(vec![item_replies(&[None, None, None])]);
        let f = s.flush(&mut o, &t, Some(1), &mut |_: String| {}).unwrap();
        let body = t.seen.borrow()[0].clone();
        assert_eq!(sent_names(&body), ["app-1", "app-2", "app-0"]);
        assert!(body.len() <= BATCH_BODY_LIMIT_BYTES, "{}", body.len());
        assert_eq!(f.accepted, 3);
        assert_eq!(o.len(), 1);
    }

    /// 先頭の 1 件が単独では収まるが、当たり直しの行と合わせると超えるとき、先頭だけで送る（当たり直しは載せない）。
    #[test]
    fn ch34_batch_probe_is_left_out_when_head_would_overflow() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(sized_req(0, "x", 400_000)).unwrap();
        let mut s = Sender::ingest();
        reject_by_version(&mut s, &mut o, 1);
        o.add(sized_req(1, "x", 700_000)).unwrap();
        o.add(sized_req(2, "x", 100)).unwrap();
        let t = FakeTransport::with(vec![item_replies(&[None])]);
        s.flush(&mut o, &t, Some(1), &mut |_: String| {}).unwrap();
        let body = t.seen.borrow()[0].clone();
        assert_eq!(sent_names(&body), ["app-1"]);
        assert!(body.len() <= BATCH_BODY_LIMIT_BYTES);
    }

    /// 履歴の大きな取り込みの後ろに積んだウィンドウの記録が、次の 1 回で出る（R69。design D3（仮））。
    #[test]
    fn history_backlog_does_not_hold_back_window_records() {
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for n in 0..(MAX_BATCH as u32 * 3) {
            let mut r = req(n);
            r.logical_source = crate::history::contract::LOGICAL_SOURCE.to_string();
            o.add(r).unwrap();
        }
        let window = req(9999);
        o.add(window.clone()).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[true; MAX_BATCH])]);
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        assert_eq!(f.sent, MAX_BATCH);
        assert!(
            !o.snapshot().iter().any(|i| i.id == window.id),
            "ウィンドウの記録が履歴の後ろで待っている"
        );
        // 履歴どうしは積んだ順のまま（先頭の MAX_BATCH - 1 件が出て、残りは後ろから）
        assert_eq!(o.len(), MAX_BATCH * 2 + 1);
        assert_eq!(
            o.snapshot()[0].event_time,
            req(MAX_BATCH as u32 - 1).event_time
        );
    }

    // ---- CH34 Task 3: 413 は割って次の契機で送り、1 件でも送れない行には送らない印を付ける ----

    /// 本文が `max_body` を超える要求に 413 を返し、それ以外は全部受理する偽の送り先。
    #[derive(Debug)]
    struct Gate {
        max_body: usize,
        seen: RefCell<Vec<String>>,
    }

    impl Gate {
        fn new(max_body: usize) -> Self {
            Self {
                max_body,
                seen: RefCell::new(Vec::new()),
            }
        }

        fn count(&self) -> usize {
            self.seen.borrow().len()
        }

        fn last(&self) -> String {
            self.seen.borrow().last().unwrap().clone()
        }
    }

    impl Transport for Gate {
        fn post(&self, _path: &str, body: &str, _version: u32) -> anyhow::Result<Reply> {
            self.seen.borrow_mut().push(body.to_string());
            if body.len() > self.max_body {
                return Ok(Reply {
                    status: 413,
                    body: "<html>Request Entity Too Large</html>".into(),
                    headers: Default::default(),
                });
            }
            let n = serde_json::from_str::<Vec<serde_json::Value>>(body)?.len();
            Ok(ok_reply(&vec![true; n]).unwrap())
        }

        fn get(&self, _path: &str) -> anyhow::Result<Reply> {
            anyhow::bail!("使わない")
        }
    }

    /// 本文でちょうど `target` バイトになる行（`app_name` を埋めて合わせる）。
    fn row_of(n: u32, target: usize) -> IngestRequest {
        let base = serde_json::to_string(&sized_req(n, "x", 0)).unwrap().len();
        let r = sized_req(n, "x", target - base);
        assert_eq!(serde_json::to_string(&r).unwrap().len(), target);
        r
    }

    fn outbox_of(
        rows: impl IntoIterator<Item = IngestRequest>,
    ) -> (tempfile::TempDir, Outbox<IngestRequest>) {
        let (tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        for r in rows {
            o.add(r).unwrap();
        }
        (tmp, o)
    }

    fn quiet() -> impl FnMut(String) {
        |_: String| {}
    }

    /// 同じ送り先へ `n` 回続けて送る（1 件だけの束が断られ続ける並びを作る）。
    fn flush_n(s: &mut Sender, o: &mut Outbox<IngestRequest>, t: &dyn Transport, n: usize) {
        for _ in 0..n {
            s.flush(o, t, Some(1), &mut quiet()).unwrap();
        }
    }

    fn count_of(body: &str) -> usize {
        serde_json::from_str::<Vec<serde_json::Value>>(body)
            .unwrap()
            .len()
    }

    // Scenario: 413 で断られた束は、次の契機で件数とバイト数を半分以下にして送る
    // Scenario: 413 で断られた契機では、送り直さない
    #[test]
    fn ch34_too_large_halves_the_next_batch() {
        // 200 件・本文 180,000 バイト（200 行 × 898 + 括弧とコンマ）
        let (_tmp, mut o) = outbox_of((0..200).map(|n| row_of(n, 898)));
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (200, 0));
        assert_eq!(t.count(), 1, "413 の契機で要求が 2 つ出た");
        assert_eq!(o.len(), 200, "413 で何かを取り除いた");
        let first = t.last();
        assert!(
            (179_000..=181_000).contains(&first.len()),
            "{}",
            first.len()
        );
        assert!(s.too_large().ids.is_empty());
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.count(), 2);
        let second = t.last();
        assert_ne!(first, second);
        assert!(count_of(&second) <= 100, "{}", count_of(&second));
        assert!(second.len() <= 90_000, "{}", second.len());
        assert_eq!(o.len(), 200);
    }

    /// 413 の次の束の件数の半分が、バイトの上限より先に効く並び（小さい行が先・大きい行が後ろ。review/code.md R2 (a)）。
    /// 件数の規則が無いと、覚えた上限（断られた本文の半分）までは小さい行が全部載り、100 件を超える
    #[test]
    fn ch34_too_large_next_batch_halves_the_count_on_its_own() {
        let rows = (0..150)
            .map(|n| row_of(n, 500))
            .chain((150..200).map(|n| row_of(n, 5_000)));
        let (_tmp, mut o) = outbox_of(rows);
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let first = t.last();
        assert_eq!(count_of(&first), 200);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let second = t.last();
        assert!(count_of(&second) <= 100, "{}", count_of(&second));
        assert!(second.len() <= first.len() / 2, "{}", second.len());
    }

    /// 413 の次の束のバイトの半分が、覚えた上限（下限 65,536）より先に効く並び（大きい行が先。review/code.md R2 (b)）。
    /// バイトの規則が無いと、下限の 65,536 まで載り、断られた本文の半分を超える
    #[test]
    fn ch34_too_large_next_batch_halves_the_bytes_on_its_own() {
        let rows = (0..2)
            .map(|n| row_of(n, 20_000))
            .chain((2..12).map(|n| row_of(n, 1_000)));
        let (_tmp, mut o) = outbox_of(rows);
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let first = t.last();
        assert_eq!(count_of(&first), 12);
        assert!(first.len() / 2 < BATCH_BODY_FLOOR_BYTES);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let second = t.last();
        assert!(
            second.len() <= first.len() / 2,
            "{} > {}",
            second.len(),
            first.len() / 2
        );
        assert!(count_of(&second) <= 6, "{}", count_of(&second));
    }

    // Scenario: 413 の次の束で、先頭の 1 件が断られた束の半分を超えるときは、その 1 件だけを送る
    /// 413 の次の束で、先頭の 1 件だけで断られた束の半分を超えるときは、その 1 件だけを送る（design D14・
    /// review/code.md R3）。その 1 件が断られれば送らない印が付き、次の契機で後ろが送られる
    #[test]
    fn ch34_too_large_halved_batch_sends_an_oversize_head_alone() {
        let (_tmp, mut o) = outbox_of([row_of(0, 900_000), row_of(1, 100_000)]);
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(count_of(&t.last()), 2);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(sent_names(&t.last()).len(), 1);
        assert_eq!(t.last().len(), 900_000 + 2, "先頭の 1 件だけの束");
        // 1 件だけの束の 413 は続けて 3 回で印になる（D15）。その間、同じ 1 件だけを送り直す
        assert_eq!(s.too_large().count, 0);
        flush_n(&mut s, &mut o, &t, 2);
        assert_eq!(s.too_large().count, 1);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.last().len(), 100_000 + 2, "後ろの 1 件が送られる");
        assert_eq!(o.len(), 2);
    }

    /// 413 の後の半分の束が網の失敗で終わっても、半分の規則は次の契機に残る（携帯と同じ。review/code.md R15）。
    /// 断られた束が 128 KiB 未満だと覚えた上限は下限の 65,536 に止まるので、規則が消えると断られた束の半分を超えて載る
    #[test]
    fn ch34_too_large_halving_survives_a_network_failure() {
        let (_tmp, mut o) = outbox_of((0..100).map(|n| row_of(n, 1_000)));
        let mut s = Sender::ingest();
        let refuse = Gate::new(0);
        s.flush(&mut o, &refuse, Some(1), &mut quiet()).unwrap();
        let first = refuse.last();
        assert_eq!(count_of(&first), 100);
        assert!(first.len() < 2 * BATCH_BODY_FLOOR_BYTES);
        // 半分にした束が届かなかった
        let down = FakeTransport::with(vec![None]);
        s.flush(&mut o, &down, Some(1), &mut quiet()).unwrap();
        let halved = count_of(&down.seen.borrow()[0]);
        assert!(halved <= 50, "{halved}");
        // 次の契機も半分のまま
        let ok = Gate::new(usize::MAX);
        let f = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert_eq!(f.sent, halved);
        assert!(ok.last().len() <= first.len() / 2);
        // 応答が来たら規則は役目を終え、覚えた上限（下限 65,536）で送る。規則が残っていれば束は断られた束の
        // 半分に収まるので、半分を超えた束で規則が消えたことを見る（件数の境目に頼らない。review/code.md R21）
        let g = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert!(
            ok.last().len() > first.len() / 2,
            "{} <= {}",
            ok.last().len(),
            first.len() / 2
        );
        assert_eq!(g.sent, 100 - f.sent, "残りが 1 つの束で送られる");
        assert_eq!(o.len(), 0);
    }

    // Scenario: 413 を返す送り先に、同じ束を 2 回続けて送らない
    #[test]
    fn ch34_too_large_does_not_repeat_the_same_batch() {
        let (_tmp, mut o) = outbox_of((0..200).map(|n| row_of(n, 1_000)));
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        for _ in 0..4 {
            s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        }
        let seen = t.seen.borrow();
        assert_eq!(seen.len(), 4);
        for w in seen.windows(2) {
            assert_ne!(w[0], w[1], "同じ束を続けて送った");
        }
        assert_eq!(o.len(), 200);
    }

    // Scenario: 413 が続いても、束の上限は 65,536 バイトより下がらない
    #[test]
    fn ch34_too_large_byte_limit_stays_above_the_floor() {
        let (_tmp, mut o) = outbox_of((0..2_000).map(|n| row_of(n, 1_000)));
        let mut s = Sender::ingest();
        let always = Gate::new(0);
        for _ in 0..10 {
            s.flush(&mut o, &always, Some(1), &mut quiet()).unwrap();
        }
        // 413 を返さなくなり、半分にした束が 1 回受け付けられた、その次の束
        let ok = Gate::new(usize::MAX);
        let f = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert_eq!(f.sent, f.accepted);
        let f = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert_eq!(f.sent, f.accepted);
        let body = ok.last();
        assert!(f.accepted >= 50, "{}", f.accepted);
        assert!(body.len() <= 65_536, "{}", body.len());
    }

    // Scenario: 契約の版で断られた行があっても、413 で割った束にはその当たり直しを足さない
    #[test]
    fn ch34_too_large_halved_batch_leaves_out_the_version_probe() {
        let (_tmp, mut o) = outbox_of([row_of(0, 900)]);
        let mut s = Sender::ingest();
        reject_by_version(&mut s, &mut o, 1);
        for n in 1..=8 {
            o.add(row_of(n, 900)).unwrap();
        }
        let t = Gate::new(0);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(count_of(&t.last()), 9, "最初の束は当たり直しを載せる");
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let names = sent_names(&t.last());
        assert!(names.len() <= 4, "{names:?}");
        assert!(!names.contains(&"app-0".to_string()), "{names:?}");
    }

    // Scenario: 1 件でも断られる記録は、後ろの記録を止めない
    #[test]
    fn ch34_too_large_single_refusal_does_not_stop_the_rest() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", 1_500_000)]);
        for n in 1..4 {
            o.add(row_of(n, 900)).unwrap();
        }
        let t = Gate::new(1_000_000);
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 3);
        assert_eq!(count_of(&t.last()), 1, "先頭だけの束");
        assert_eq!(o.len(), 4);
        let head = o.snapshot()[0].id;
        assert_eq!(s.too_large().ids, vec![head]);
        // バイト数は断られた本文（`[` と `]` を含む）の長さ。理由は 413（携帯の台帳と同じ定義。review/code.md R16）
        let w = s.too_large();
        assert_eq!((w.bytes, w.over_limit), (t.last().len(), 0));
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (3, 3));
        assert!(!t.last().contains("app-0-"), "断られた行をまた載せた");
        assert_eq!(o.len(), 1);
        assert_eq!(o.snapshot()[0].id, head, "断られた行が未送信に残っていない");
    }

    // Scenario: 取り込み口の上限を超える 1 件は、送らずに残し、後ろを送る
    // Scenario: 送らない記録だけが残っても、送り直さない
    #[test]
    fn ch34_too_large_row_over_the_ingest_limit_is_kept_and_not_sent() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", INGEST_BODY_LIMIT_BYTES + 100)]);
        for n in 1..3 {
            o.add(row_of(n, 900)).unwrap();
        }
        let head = o.snapshot()[0].id;
        let t = AcceptAll {
            seen: RefCell::new(Vec::new()),
        };
        let mut s = Sender::ingest();
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (2, 2));
        assert_eq!(t.seen.borrow().len(), 1);
        assert!(!t.seen.borrow()[0].contains("app-0-"));
        assert_eq!(o.len(), 1);
        assert_eq!(o.snapshot()[0].id, head);
        // 送らない行だけが残った: 要求を出さない
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (0, 0));
        assert_eq!(t.seen.borrow().len(), 1);
        assert!(!s.last_outcome().posted);
        assert_eq!(o.len(), 1);
    }

    // Scenario: 断られて飛ばしている記録の当たり直しにも、送らない記録を載せない
    #[test]
    fn ch34_too_large_probe_carries_only_the_skipped_row() {
        let (_tmp, mut o) = outbox_of([row_of(0, 900)]);
        let mut s = Sender::ingest();
        reject_by_version(&mut s, &mut o, 1);
        o.add(sized_req(1, "x", INGEST_BODY_LIMIT_BYTES + 100))
            .unwrap();
        let t = Gate::new(usize::MAX);
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert_eq!(sent_names(&t.last()), ["app-0"]);
        assert_eq!(o.len(), 1);
        assert_eq!(s.too_large().count, 1);
    }

    // Scenario: 契約の版の待ちを抜けても、送らない印は消えない
    #[test]
    fn ch34_too_large_mark_survives_clear_skipped_and_retry_all() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", INGEST_BODY_LIMIT_BYTES + 100)]);
        o.add(row_of(1, 900)).unwrap();
        let t = Gate::new(usize::MAX);
        let mut s = Sender::ingest();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(o.len(), 1);
        s.clear_skipped();
        let before = t.count();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.count(), before, "送らない行を載せた要求が出た");
        assert_eq!(s.too_large().count, 1);
        // 全部が飛ばされた読み直し（retry_all）でも、送らない行は載らない
        o.add(row_of(2, 900)).unwrap();
        let reject = FakeTransport::with(vec![item_replies(&[Some("unknown_source")])]);
        s.flush(&mut o, &reject, Some(1), &mut quiet()).unwrap();
        let retry = Gate::new(usize::MAX);
        s.flush(&mut o, &retry, Some(1), &mut quiet()).unwrap();
        assert_eq!(sent_names(&retry.last()), ["app-2"]);
        assert_eq!(s.too_large().count, 1);
    }

    // Scenario: 起動し直すと、1 件で断られた記録をもう一度送る
    #[test]
    fn ch34_too_large_restart_sends_the_row_again() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", 1_500_000)]);
        let t = Gate::new(1_000_000);
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 3);
        assert_eq!(s.too_large().count, 1);
        let again = Gate::new(usize::MAX);
        let f = Sender::ingest()
            .flush(&mut o, &again, Some(1), &mut quiet())
            .unwrap();
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert!(o.is_empty());
    }

    /// 1 件だけの束の 413 は上限を縮めず、次の束に半分の規則も当てない（D5）。
    #[test]
    fn ch34_too_large_single_refusal_keeps_limit_and_count() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", 1_500_000)]);
        for n in 1..=100 {
            o.add(row_of(n, 1_000)).unwrap();
        }
        let t = Gate::new(1_000_000);
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 3);
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (100, 100), "半分の規則を当てた");
        assert_eq!(s.byte_limit, BATCH_BODY_LIMIT_BYTES);
    }

    /// 送らない行の件数・バイト数・識別子を読める（Task 4 が使う）。
    #[test]
    fn ch34_too_large_reader_reports_count_bytes_and_ids() {
        let big = sized_req(0, "x", INGEST_BODY_LIMIT_BYTES + 100);
        let big_len = serde_json::to_string(&big).unwrap().len();
        let (_tmp, mut o) = outbox_of([big]);
        o.add(row_of(1, 900)).unwrap();
        let head = o.snapshot()[0].id;
        let mut s = Sender::ingest();
        assert_eq!(s.too_large(), Withheld::default());
        let t = Gate::new(usize::MAX);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        let w = s.too_large();
        assert_eq!((w.count, w.bytes, w.ids), (1, big_len + 2, vec![head]));
        // 未送信から無くなった行の印は外れる
        o.remove(&[head]).unwrap();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(s.too_large(), Withheld::default());
    }

    /// 413 のログは件数・バイト数・状態符号だけで、本文を載せない。
    #[test]
    fn ch34_too_large_log_has_counts_only() {
        let (_tmp, mut o) = outbox_of((0..3).map(|n| row_of(n, 900)));
        let t = Gate::new(0);
        let mut lines = Vec::new();
        Sender::ingest()
            .flush(&mut o, &t, Some(1), &mut |l| lines.push(l))
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("kind=send_too_large "), "{}", lines[0]);
        assert!(lines[0].contains("count=3") && lines[0].contains("error=413"));
        assert!(lines[0].contains("bytes="));
        assert!(!lines[0].contains("app-"));
    }

    // ---- CH34 Task 11: 1 件だけの束の 413 は続けて 3 回で印にし、印の記録は 24 時間ごとに送り直す ----

    /// 送り先の 1 回分の振る舞い。
    #[derive(Debug)]
    enum Step {
        /// その状態符号で答える（413・500 など。本文は読まれない）
        Status(u16),
        /// 1 件ごとの結果で断る
        Reject,
        /// 届かない（網の失敗）
        Down,
    }

    /// 台本どおりに答える送り先。台本が尽きたら全部受理する。
    #[derive(Debug)]
    struct Scripted {
        script: RefCell<std::collections::VecDeque<Step>>,
        seen: RefCell<Vec<String>>,
    }

    impl Scripted {
        fn new(steps: impl IntoIterator<Item = Step>) -> Self {
            Self {
                script: RefCell::new(steps.into_iter().collect()),
                seen: RefCell::new(Vec::new()),
            }
        }

        fn last(&self) -> String {
            self.seen.borrow().last().unwrap().clone()
        }

        fn count(&self) -> usize {
            self.seen.borrow().len()
        }
    }

    impl Transport for Scripted {
        fn post(&self, _path: &str, body: &str, _version: u32) -> anyhow::Result<Reply> {
            self.seen.borrow_mut().push(body.to_string());
            let n = count_of(body);
            match self.script.borrow_mut().pop_front() {
                Some(Step::Status(status)) => Ok(Reply {
                    status,
                    body: String::new(),
                    headers: Default::default(),
                }),
                Some(Step::Reject) => Ok(item_replies(&vec![Some("unknown_source"); n]).unwrap()),
                Some(Step::Down) => anyhow::bail!("届かない"),
                None => Ok(ok_reply(&vec![true; n]).unwrap()),
            }
        }

        fn get(&self, _path: &str) -> anyhow::Result<Reply> {
            anyhow::bail!("使わない")
        }
    }

    /// 注入した時計で、24 時間を進められる送り手。
    fn timed_sender() -> (Sender, std::sync::Arc<std::sync::atomic::AtomicU64>) {
        let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_000_000));
        let reader = now.clone();
        let s =
            Sender::ingest().with_clock(move || reader.load(std::sync::atomic::Ordering::SeqCst));
        (s, now)
    }

    fn advance(now: &std::sync::atomic::AtomicU64, sec: u64) {
        now.fetch_add(sec, std::sync::atomic::Ordering::SeqCst);
    }

    /// 24 時間（定数から写さず直書き。定数を変えたら試験が落ちる。review/code.md R23）
    const DAY: u64 = 86_400;

    /// 先頭が `app-0-`、後ろに `app-1-` の小さな行がある溜まり。
    fn head_and_small(head_bytes: usize) -> (tempfile::TempDir, Outbox<IngestRequest>) {
        outbox_of([row_of(0, head_bytes), row_of(1, 1_000)])
    }

    fn is_only_head(body: &str) -> bool {
        count_of(body) == 1 && body.contains("app-0-")
    }

    /// 先頭の 1 件が 3 回 413 になり、印が付いた状態にする（2 件の束の 413 のあと、その 1 件だけの束が続けて 3 回）。
    fn marked_head(s: &mut Sender, o: &mut Outbox<IngestRequest>) -> Scripted {
        let t = Scripted::new((0..4).map(|_| Step::Status(413)));
        flush_n(s, o, &t, 4);
        assert_eq!(s.too_large().count, 1);
        t
    }

    // Scenario: 1 件だけの束の 413 が 2 回までなら、送らない印を付けずに同じ 1 件を送り直す
    #[test]
    fn ch34_single413_two_refusals_leave_no_mark_and_resend_the_same_one() {
        // 100,000 バイト（65,536 を超える）の先頭。2 件の束 → 1 件の束の 1 回目 → 2 回目
        let (_tmp, mut o) = head_and_small(100_000);
        let t = Scripted::new((0..4).map(|_| Step::Status(413)));
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 3);
        assert_eq!(s.too_large().count, 0, "2 回の 413 で印を付けた");
        assert_eq!(o.len(), 2);
        let seen = t.seen.borrow();
        assert!(is_only_head(&seen[1]) && is_only_head(&seen[2]), "{seen:?}");
        drop(seen);
        // 3 回目の契機の要求もその 1 件だけ
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()));
        assert_eq!(s.too_large().count, 1, "3 回目の 413 で印が付く");
    }

    // Scenario: 同じ 1 件だけの束が続けて 3 回 413 なら、大きさに依らず送らない印を付ける
    #[test]
    fn ch34_single413_three_in_a_row_mark_the_row_whatever_its_size() {
        let (_tmp, mut o) = head_and_small(1_000);
        let t = Scripted::new((0..4).map(|_| Step::Status(413)));
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 4);
        let head = o.snapshot()[0].id;
        assert_eq!(s.too_large().ids, vec![head]);
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert!(t.last().contains("app-1-") && !t.last().contains("app-0-"));
        assert_eq!(o.len(), 1);
        assert_eq!(
            o.snapshot()[0].id,
            head,
            "印の付いた記録が未送信に残っていない"
        );
    }

    // Scenario: 1 件だけの束の 413 の間に別の応答が返っても、413 の数を保つ
    #[test]
    fn ch34_single413_other_response_keeps_the_count() {
        let (_tmp, mut o) = head_and_small(1_000);
        let t = Scripted::new([413, 413, 413, 500, 413].map(Step::Status));
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 4);
        assert_eq!(s.too_large().count, 0);
        assert!(is_only_head(&t.seen.borrow()[3]), "500 の回");
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()), "500 の後の契機");
        assert_eq!(s.too_large().count, 1, "最後の 413 で印が付く");
    }

    // Scenario: 1 件だけの束の要求が届かなかった回は、413 の数を変えない
    #[test]
    fn ch34_single413_unreachable_round_keeps_the_count() {
        let (_tmp, mut o) = head_and_small(1_000);
        let t = Scripted::new([
            Step::Status(413),
            Step::Status(413),
            Step::Status(413),
            Step::Down,
            Step::Status(413),
        ]);
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 4);
        assert_eq!(s.too_large().count, 0);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()), "届かなかった後の契機");
        assert_eq!(s.too_large().count, 1);
    }

    /// 版 A が一時的に下がって数えている記録が送れない契機があっても、413 の数を保つ（携帯と同じ。review/code.md R32）
    #[test]
    fn ch34_single413_lower_contract_version_round_keeps_the_count() {
        let (_tmp, mut o) = head_and_small(1_000);
        let t = Scripted::new((0..4).map(|_| Step::Status(413)));
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 3);
        let f = s.flush(&mut o, &t, Some(0), &mut quiet()).unwrap();
        assert_eq!(f.sent, 0, "版 A を超える行を送った");
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()));
        assert_eq!(s.too_large().count, 1, "版の下がった契機で数が消えた");
    }

    /// 1 件ごとの結果で断られたら、数は消える（今どおり飛ばす。D16（仮））。
    #[test]
    fn ch34_single413_item_rejection_clears_the_count() {
        let (_tmp, mut o) = outbox_of([row_of(0, 1_000)]);
        let t = Scripted::new([
            Step::Status(413),
            Step::Status(413),
            Step::Reject,
            Step::Status(413),
        ]);
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 4);
        assert_eq!(s.too_large().count, 0, "数を消さずに 3 回目になった");
        assert_eq!(o.len(), 1);
    }

    // Scenario: どの要求にも 413 を返す送り先でも、記録は捨てずに残る
    #[test]
    fn ch34_single413_always_refusing_destination_keeps_every_row() {
        let (_tmp, mut o) = outbox_of((0..3).map(|n| row_of(n, 1_000)));
        let t = Gate::new(0);
        let mut s = Sender::ingest();
        for _ in 0..200 {
            if s.too_large().count == 3 {
                break;
            }
            s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        }
        assert_eq!(s.too_large().count, 3, "3 件とも印が付かなかった");
        assert_eq!(o.len(), 3);
        let seen = t.seen.borrow();
        for w in seen.windows(2) {
            if count_of(&w[0]) >= 2 && count_of(&w[1]) >= 2 {
                assert_ne!(w[0], w[1], "2 件以上の束を続けて同じに送った");
            }
        }
    }

    // Scenario: 413 で送らない印を付けた記録は、24 時間後にその 1 件だけで送り直す
    #[test]
    fn ch34_single413_marked_row_is_resent_alone_after_24_hours() {
        let (_tmp, mut o) = head_and_small(1_000);
        let (mut s, now) = timed_sender();
        let _ = marked_head(&mut s, &mut o);
        o.add(row_of(2, 1_000)).unwrap();
        advance(&now, DAY);
        let ok = Scripted::new([]);
        let f = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert!(is_only_head(&ok.last()), "その契機の要求は 1 件だけ");
        assert_eq!(s.too_large().count, 0);
        assert!(!o.snapshot().iter().any(|r| r.payload["app_name"]
            .as_str()
            .unwrap()
            .starts_with("app-0-")));
        // 後ろの記録は次の契機で流れる
        s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert!(ok.last().contains("app-2-"));
    }

    // Scenario: 24 時間後の送り直しも 413 なら、印を残してまた 24 時間待つ
    #[test]
    fn ch34_single413_resend_refused_again_waits_another_24_hours() {
        let (_tmp, mut o) = head_and_small(1_000);
        let (mut s, now) = timed_sender();
        let _ = marked_head(&mut s, &mut o);
        advance(&now, DAY);
        let t = Scripted::new([Step::Status(413)]);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()));
        // 24 時間に満たない契機は、その記録を載せない
        advance(&now, DAY - 1);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(
            !t.last().contains("app-0-"),
            "24 時間に満たないのに送り直した"
        );
        assert_eq!(s.too_large().count, 1);
        assert!(o.snapshot().iter().any(|r| r.payload["app_name"]
            .as_str()
            .unwrap()
            .starts_with("app-0-")));
        // また 24 時間経てば送り直す。印を付け直しても 3 回を数え直さず、413 1 回で印は残る
        advance(&now, 1);
        let before = t.count();
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.count(), before + 1);
        assert!(is_only_head(&t.last()));
    }

    /// 印を付けた時に時計が進んでいて後で戻っても、送り直しは「戻った幅＋24 時間」遅れない
    /// （時計が印の時刻より前にあれば、次の契機で送り直す。review/code.md R24）
    #[test]
    fn ch34_single413_clock_set_back_does_not_delay_the_resend() {
        let (_tmp, mut o) = head_and_small(1_000);
        let (mut s, now) = timed_sender();
        let start = now.load(std::sync::atomic::Ordering::SeqCst);
        advance(&now, 365 * DAY);
        let _ = marked_head(&mut s, &mut o);
        // 時計を戻す（印の 1 年前＋3 日）
        now.store(start + 3 * DAY, std::sync::atomic::Ordering::SeqCst);
        let ok = Scripted::new([]);
        let f = s.flush(&mut o, &ok, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&ok.last()), "時計が戻った後に送り直さない");
        assert_eq!((f.sent, f.accepted), (1, 1));
        assert_eq!(s.too_large().count, 0);
    }

    // Scenario: 取り込み口の上限を超える記録は、24 時間経っても送り直さない
    #[test]
    fn ch34_single413_over_limit_row_is_never_resent() {
        let (_tmp, mut o) = outbox_of([sized_req(0, "x", INGEST_BODY_LIMIT_BYTES + 100)]);
        let (mut s, now) = timed_sender();
        let t = Scripted::new([]);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(s.too_large().over_limit, 1);
        advance(&now, 3 * DAY);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.count(), 0, "上限を超える記録を載せた要求が出た");
        assert!(!s.last_outcome().posted);
        assert_eq!(o.len(), 1);
    }

    // Scenario: 24 時間後の送り直しが届かなければ、次の契機でもう一度その 1 件だけを送る
    #[test]
    fn ch34_single413_resend_that_did_not_arrive_is_tried_again_next_round() {
        let (_tmp, mut o) = head_and_small(1_000);
        let (mut s, now) = timed_sender();
        let _ = marked_head(&mut s, &mut o);
        advance(&now, DAY);
        let t = Scripted::new([Step::Down]);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()));
        let f = s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()), "次の契機の要求");
        assert_eq!((f.sent, f.accepted), (1, 1));
    }

    // Scenario: 24 時間後の送り直しに 413 と受理以外の応答が返っても、印を残す
    #[test]
    fn ch34_single413_resend_answered_otherwise_keeps_the_mark() {
        let (_tmp, mut o) = head_and_small(1_000);
        let (mut s, now) = timed_sender();
        let _ = marked_head(&mut s, &mut o);
        advance(&now, DAY);
        let t = Scripted::new([Step::Status(500)]);
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(is_only_head(&t.last()));
        s.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert!(
            !t.last().contains("app-0-"),
            "24 時間に満たないのに送り直した"
        );
        assert_eq!(s.too_large().count, 1);
        assert!(o.snapshot().iter().any(|r| r.payload["app_name"]
            .as_str()
            .unwrap()
            .starts_with("app-0-")));
    }

    // Scenario: 起動し直すと、1 件だけの束の 413 の数は 0 から数える
    #[test]
    fn ch34_single413_restart_counts_from_zero() {
        let (_tmp, mut o) = outbox_of([row_of(0, 1_000)]);
        let t = Scripted::new((0..3).map(|_| Step::Status(413)));
        let mut s = Sender::ingest();
        flush_n(&mut s, &mut o, &t, 2);
        assert_eq!(s.too_large().count, 0);
        // 起動し直し（新しい送り手）。同じ 1 件の束がまた 413 になっても印は付かない
        let mut again = Sender::ingest();
        again.flush(&mut o, &t, Some(1), &mut quiet()).unwrap();
        assert_eq!(t.count(), 3);
        assert_eq!(again.too_large().count, 0, "数が起動し直しを越えて残った");
    }

    /// 確かめの返事を読んで、その版で 1 回送る。
    fn flush_after_check(
        s: &mut Sender,
        o: &mut Outbox<IngestRequest>,
        t: &FakeTransport,
    ) -> (ContractAnswer, Flushed) {
        let answer = read_contract_answer(&t.get("/contract"));
        let a = match answer {
            ContractAnswer::Version(a) => Some(a),
            _ => None,
        };
        let mut log = |_: String| {};
        (answer, s.flush(o, t, a, &mut log).unwrap())
    }

    // Scenario: PC は S-01 が受け付ける版の行だけを送り、新しい版の行を残す
    #[test]
    fn st50_sender_sends_accepted_versions_only() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add_many_at(vec![req(1), req(2)], 1).unwrap();
        o.add_many_at(vec![req(3)], 2).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[true, true])]);
        t.contract.borrow_mut().push(version_reply(1));
        let mut s = Sender::ingest();
        let (_, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(f.sent, 2);
        assert_eq!(app_names(&t.seen.borrow()[0]), ["app-1", "app-2"]);
        assert_eq!(o.len(), 1, "新しい版の行が残っていない");
        assert_eq!(o.snapshot()[0].contract_version, 2);
        assert!(s.last_outcome().ahead, "版 > A の行があるのに印が立たない");
        assert_eq!(*t.versions.borrow(), [1], "見出しは載せた行の版");
        assert!(s.skipped.is_empty(), "送っていない行に飛ばす印を付けている");
    }

    // Scenario: PC は積んだ時の版を 1 行ごとに持ち、更新の後も変えない
    #[test]
    fn st50_sender_burned_version_kept() {
        let path = kept_tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path.clone()).unwrap();
        // 版 1 の時に積み、その後に版が上がった（送る側は積んだ版を上書きしない）
        o.add_many_at(vec![req(1)], 1).unwrap();
        o.add_many_at(vec![req(2)], 2).unwrap();
        drop(o);
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        let t = FakeTransport::with(vec![ok_reply(&[true, true])]);
        t.contract.borrow_mut().push(version_reply(2));
        let mut s = Sender::ingest();
        flush_after_check(&mut s, &mut o, &t);
        let sent: Vec<serde_json::Value> = serde_json::from_str(&t.seen.borrow()[0]).unwrap();
        assert_eq!(sent[0]["contract_version"], 1, "更新の後に版が書き換わった");
        assert_eq!(sent[1]["contract_version"], 2);
        // 既定の積み方は今の版を焼く
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add(at_version(3, 99)).unwrap();
        assert_eq!(
            o.snapshot()[0].contract_version,
            crate::contract::CONTRACT_VERSION
        );
    }

    // Scenario: PC の版を持たない古い行は版 1 として送られる
    #[test]
    fn st50_sender_unversioned_row_is_v1() {
        let path = kept_tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path.clone()).unwrap();
        o.add(req(1)).unwrap();
        drop(o);
        // ST50 より前の形の行（版の欄が無い）に書き換える
        let text = std::fs::read_to_string(&path).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        v.as_object_mut().unwrap().remove("contract_version");
        std::fs::write(&path, format!("{v}\n")).unwrap();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        assert_eq!(o.snapshot()[0].contract_version, 1);
        let t = FakeTransport::with(vec![ok_reply(&[true])]);
        t.contract.borrow_mut().push(version_reply(1));
        let mut s = Sender::ingest();
        flush_after_check(&mut s, &mut o, &t);
        let sent: Vec<serde_json::Value> = serde_json::from_str(&t.seen.borrow()[0]).unwrap();
        assert_eq!(sent[0]["contract_version"], 1);
        assert!(o.is_empty());
    }

    // Scenario: PC の要求の見出しは載せた行の版の最大になる
    #[test]
    fn st50_sender_header_is_batch_max() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add_many_at(vec![req(1)], 1).unwrap();
        o.add_many_at(vec![req(2)], 2).unwrap();
        o.add_many_at(vec![req(3)], 3).unwrap();
        // A = 2: 版 1 と 2 が 1 回に混ざり、見出しは 2（A の 2 でも、行の 3 でもない）
        let t = FakeTransport::with(vec![ok_reply(&[true, true])]);
        t.contract.borrow_mut().push(version_reply(2));
        let mut s = Sender::ingest();
        flush_after_check(&mut s, &mut o, &t);
        assert_eq!(*t.versions.borrow(), [2]);
        // A = 5 でも、載せた行の最大（3）。A ではない
        let t = FakeTransport::with(vec![ok_reply(&[true])]);
        t.contract.borrow_mut().push(version_reply(5));
        flush_after_check(&mut s, &mut o, &t);
        assert_eq!(*t.versions.borrow(), [3]);
    }

    // Scenario: 問い合わせの口が無い S-01 には PC も何も送らない
    #[test]
    fn st50_sender_no_contract_endpoint() {
        let readings = [
            Some(Reply {
                status: 404,
                body: String::new(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 200,
                body: "<html>sign in</html>".into(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 200,
                body: r#"{"other":1}"#.into(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 200,
                body: r#"{"contract_version":"2"}"#.into(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 200,
                body: r#"{"contract_version":0}"#.into(),
                headers: Default::default(),
            }),
        ];
        let want = [
            ContractAnswer::NoEndpoint,
            ContractAnswer::Unreadable,
            ContractAnswer::Unreadable,
            ContractAnswer::Unreadable,
            ContractAnswer::Unreadable,
        ];
        for (reading, want) in readings.into_iter().zip(want) {
            let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
            o.add(req(1)).unwrap();
            let t = FakeTransport::with(vec![ok_reply(&[true])]);
            t.contract.borrow_mut().push(reading);
            let mut s = Sender::ingest();
            let (answer, f) = flush_after_check(&mut s, &mut o, &t);
            assert_eq!(answer, want);
            assert_eq!(f.sent, 0);
            assert!(t.seen.borrow().is_empty(), "読めない答えなのに送った");
            assert_eq!(o.len(), 1, "行が減っている");
        }
    }

    // Scenario: 426 で断られた PC の要求の行は 1 件も取り除かれない
    #[test]
    fn st50_sender_426_removes_nothing() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add_many_at(vec![req(1), req(2)], 1).unwrap();
        let refused = Some(Reply {
            status: 426,
            body: r#"{"error":"contract_unsupported","contract_version":1}"#.into(),
            headers: Default::default(),
        });
        let t = FakeTransport::with(vec![refused, ok_reply(&[true, true])]);
        t.contract
            .borrow_mut()
            .extend([version_reply(1), version_reply(1)]);
        let mut s = Sender::ingest();
        let (_, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(f.accepted, 0);
        assert_eq!(o.len(), 2);
        assert!(s.last_outcome().refused);
        assert!(s.skipped.is_empty(), "426 で飛ばす印を付けた");
        // 印が無いので、次の回も同じ先頭から送られる
        flush_after_check(&mut s, &mut o, &t);
        assert_eq!(app_names(&t.seen.borrow()[1]), ["app-1", "app-2"]);
        assert!(o.is_empty());
    }

    // Scenario: 契約の版で止まっている間も PC は行を捨てない
    #[test]
    fn st50_sender_never_drops_when_held() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        // 100 日分（1 日 288 行）。半分は新しい版、半分は 404 の間に積んだ版 1
        let rows: Vec<IngestRequest> = (0..100 * 288).map(req).collect();
        let total = rows.len();
        o.add_many_at(rows[..total / 2].to_vec(), 1).unwrap();
        o.add_many_at(rows[total / 2..].to_vec(), 2).unwrap();
        let mut s = Sender::ingest();
        let mut log = |_: String| {};
        for answer in [None, None] {
            s.flush(&mut o, &FakeTransport::default(), answer, &mut log)
                .unwrap();
            assert_eq!(o.len(), total, "答えが読めない間に減った");
        }
        // 版 0 しか受け付けない（どの行も新しい）状態を何度繰り返しても減らない
        for _ in 0..3 {
            let t = FakeTransport::default();
            let f = s.flush(&mut o, &t, Some(0), &mut log).unwrap();
            assert_eq!(f.sent, 0);
            assert!(t.seen.borrow().is_empty());
            assert_eq!(o.len(), total);
        }
        assert!(s.last_outcome().ahead);
    }

    // Scenario: S-01 を更新すると PC に残っていた記録がそのまま入る
    #[test]
    fn st50_sender_resumes_after_update() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add_many_at(vec![req(1), req(2)], 2).unwrap();
        let rejected = Some(Reply {
            status: 200,
            body: serde_json::json!([
                {"id": null, "duplicate": false, "accepted": false, "error": "unknown_field"},
                {"id": null, "duplicate": false, "accepted": false, "error": "contract_unsupported"}
            ])
            .to_string(),
            headers: Default::default(),
        });
        let t = FakeTransport::with(vec![rejected, ok_reply(&[true, true])]);
        // 1 回目は古い S-01（A = 2 と答えたが断られた）。2 回目は更新後
        t.contract
            .borrow_mut()
            .extend([version_reply(2), version_reply(2)]);
        let dir = tempfile::TempDir::new().unwrap();
        let mut gate = crate::contract_gate::ContractGate::new(dir.path());
        let mut log = |_: String| {};
        let now = chrono::Utc::now();
        let mut s = Sender::ingest();
        let (answer, _) = flush_after_check(&mut s, &mut o, &t);
        assert!(s.last_outcome().rejected_by_version);
        assert_eq!(o.len(), 2);
        assert_eq!(s.skipped.len(), 2, "飛ばす印が付いていない");
        // 断られた契機では待つ状態に入り、印は捨てない
        assert!(!gate.observe(answer, now, &[s.last_outcome()], &mut log));
        assert!(gate.waiting());
        assert_eq!(s.skipped.len(), 2);
        // 更新した S-01 に戻った契機: 送れて、待つ状態を抜ける。
        // runtime と同じく、抜けたら印を捨てる（design D14）
        let (answer, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(answer, ContractAnswer::Version(2));
        assert_eq!(f.accepted, 2);
        assert!(o.is_empty());
        assert!(gate.observe(answer, now, &[s.last_outcome()], &mut log));
        s.clear_skipped();
        assert!(!gate.waiting() && s.skipped.is_empty());
        let sent: Vec<serde_json::Value> = serde_json::from_str(&t.seen.borrow()[1]).unwrap();
        assert_eq!(sent[0]["contract_version"], 2, "積んだ版のまま送る");
    }

    /// 1 件ごとの結果を決め打つ（`Some(種別)` は断り）。
    fn item_replies(items: &[Option<&str>]) -> Option<Reply> {
        let items: Vec<serde_json::Value> = items
            .iter()
            .map(|e| {
                serde_json::json!({"id": null, "duplicate": false, "accepted": e.is_none(),
                                   "error": e})
            })
            .collect();
        Some(Reply {
            status: 200,
            body: serde_json::to_string(&items).unwrap(),
            headers: Default::default(),
        })
    }

    /// 版で断られた行が残っている間は、新しい行が受け付けられても待ちを抜けない（final review R2）。
    /// 抜けると通知と出した時刻が消え、次の契機で断られ直して通知が出直す（Q5 の「止まった時に 1 回」が崩れる）。
    // Scenario: 契約の版で止まると PC に通知が 1 回出る
    #[test]
    fn st50_sender_version_rejected_rows_keep_waiting_while_new_rows_pass() {
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        let old = req(1);
        o.add_many_at(vec![old.clone()], 1).unwrap();
        let t = FakeTransport::with(vec![
            // 1 回目: 古い S-01 が知らない欄で断る
            item_replies(&[Some("unknown_field")]),
            // 2 回目: 新しい行は受け付け、当たり直した古い行はまた断る
            item_replies(&[None, Some("unknown_field")]),
            // 3 回目（S-01 を更新した後）: 新しい行も当たり直した古い行も受け付ける
            item_replies(&[None, None]),
        ]);
        t.contract
            .borrow_mut()
            .extend([version_reply(1), version_reply(1), version_reply(1)]);
        let dir = tempfile::TempDir::new().unwrap();
        let mut gate = crate::contract_gate::ContractGate::new(dir.path());
        let mut log = |_: String| {};
        let now = chrono::Utc::now();
        let mut s = Sender::ingest();

        let (answer, _) = flush_after_check(&mut s, &mut o, &t);
        assert!(!gate.observe(answer, now, &[s.last_outcome()], &mut log));
        assert!(gate.waiting(), "版で断られて待つ状態に入っていない");

        o.add_many_at(vec![req(2)], 1).unwrap();
        let (answer, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(f.accepted, 1, "新しい行が送れていない");
        assert!(
            s.last_outcome().rejected_by_version,
            "断られた行が残っているのに（d）が落ちた"
        );
        assert!(
            !gate.observe(answer, now, &[s.last_outcome()], &mut log),
            "新しい行が受け付けられただけで待ちを抜けた"
        );
        assert!(gate.waiting());
        assert_eq!(o.snapshot().len(), 1, "断られた行を捨てた");
        let second: Vec<serde_json::Value> = serde_json::from_str(&t.seen.borrow()[1]).unwrap();
        assert_eq!(second.len(), 2, "断られた行を 1 件だけ当たり直していない");

        o.add_many_at(vec![req(3)], 1).unwrap();
        let (answer, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(f.accepted, 2);
        assert!(o.is_empty());
        assert!(!s.last_outcome().rejected_by_version);
        assert!(
            gate.observe(answer, now, &[s.last_outcome()], &mut log),
            "断られた行が受け付けられたのに待ちを抜けない"
        );
    }

    #[test]
    fn st50_sender_transient_is_not_held() {
        for reply in [
            None,
            Some(Reply {
                status: 401,
                body: String::new(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 403,
                body: String::new(),
                headers: Default::default(),
            }),
            Some(Reply {
                status: 503,
                body: "<html>".into(),
                headers: Default::default(),
            }),
        ] {
            assert_eq!(
                read_contract_answer(&reply.map_or_else(|| Err(anyhow::anyhow!("x")), Ok)),
                ContractAnswer::Transient
            );
        }
        let mut o: Outbox<IngestRequest> = Outbox::open(kept_tmp_path()).unwrap();
        o.add_many_at(vec![req(1)], 2).unwrap();
        let t = FakeTransport::default();
        t.contract.borrow_mut().push(None);
        let mut s = Sender::ingest();
        let (answer, f) = flush_after_check(&mut s, &mut o, &t);
        assert_eq!(answer, ContractAnswer::Transient);
        assert_eq!(f.sent, 0);
        assert_eq!(
            s.last_outcome(),
            SendOutcome::default(),
            "止まった状態になった"
        );
        assert_eq!(o.len(), 1);
    }

    /// 1 回だけ応答する本物の HTTP の相手。受け取った要求の頭と本文を返す。
    fn one_shot_server(
        status: &'static str,
        body: String,
    ) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            // 頭と Content-Length ぶんの本文を読む
            loop {
                let n = sock.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len || n == 0 {
                        break;
                    }
                }
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            sock.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf).to_string()
        });
        (addr, h)
    }

    /// 途切れの問い合わせは**自分の利用者**で判定させる（review/code.md R13 / design D29（仮））。
    /// 付けないとサーバは既定の利用者で判定し、記録が届いているソースまで途切れで返る。
    #[test]
    fn outage_query_sends_device_and_user() {
        use crate::outage_notice::OutageQuery as _;
        let user = uuid::Uuid::parse_str("6f1c2a4e-0b7d-4e8a-9c3f-1d2e3f4a5b6c").unwrap();
        let body = serde_json::json!({"status": "warming_up", "judged_at": "2026-10-15T00:00:00Z"})
            .to_string();
        let (base, server) = one_shot_server("200 OK", body);
        let q = HttpOutageQuery::new(&base, "secret-token-0123456789", user);
        let _ = q.fetch("pc-1");
        let seen = server.join().unwrap();
        let line = seen.lines().next().unwrap_or_default();

        assert!(line.starts_with("GET /outages?"), "{line}");
        assert!(
            line.contains("device_id=pc-1"),
            "端末が付いていない: {line}"
        );
        assert!(
            line.contains(&format!("user_id={user}")),
            "利用者が付いていない: {line}"
        );
    }

    /// **本物の HTTP で合言葉を送り、400 の本文を読む**（R5 / R22）。
    /// 400 は「1 件も受け付けなかった」で、理由は本文の 1 件ごとの結果にある。
    #[test]
    fn http_transport_sends_bearer_and_reads_400_body() {
        let body = serde_json::json!([{"id": null, "duplicate": false,
                                        "accepted": false, "error": "unknown_source"}])
        .to_string();
        let (base, server) = one_shot_server("400 Bad Request", body);
        let t = HttpTransport::new(&base, "secret-token-0123456789");
        let (_tmp, path) = tmp_path();
        let mut o: Outbox<IngestRequest> = Outbox::open(path).unwrap();
        o.add(req(1)).unwrap();
        let mut s = Sender::ingest();
        let mut lines = Vec::new();
        let mut log = |l: String| lines.push(l);
        let f = s.flush(&mut o, &t, Some(1), &mut log).unwrap();
        let seen = server.join().unwrap();

        assert!(
            seen.to_ascii_lowercase()
                .contains("authorization: bearer secret-token-0123456789"),
            "合言葉が送られていない: {seen}"
        );
        assert!(seen.starts_with("POST /ingest "), "{seen}");
        assert_eq!(f.accepted, 0);
        assert_eq!(o.len(), 1, "断られた記録を捨てた");
        assert!(
            lines.iter().any(|l| l.contains("error=unknown_source")),
            "400 の本文の理由が読めていない: {lines:?}"
        );
        // 合言葉は Debug にも出ない（R11）
        assert!(!format!("{t:?}").contains("secret-token"));
    }

    /// 止める時間の問い合わせは、見回りを長く止めないよう短く諦める。
    #[test]
    fn pauses_give_up_early() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", silent.local_addr().unwrap());
        let t = HttpTransport::new(&base, "secret-token-0123456789");
        let began = std::time::Instant::now();
        assert!(t.get("/pauses?user_id=x").is_err());
        assert!(began.elapsed().as_secs() < PAUSES_TIMEOUT_SEC + 5);
    }

    /// 応答しない相手を**無期限に待たない**（R22）。
    #[test]
    fn http_transport_has_timeouts() {
        const { assert!(REQUEST_TIMEOUT_SEC < crate::runtime::SUSPEND_GAP_SEC as u64) };
        const { assert!(CONNECT_TIMEOUT_SEC <= REQUEST_TIMEOUT_SEC) };
    }
}
