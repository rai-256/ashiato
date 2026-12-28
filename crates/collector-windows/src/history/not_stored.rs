// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! S-01 が「本人が止めた時間の物」として入れなかった訪問の控え（issue #612。取り決めの 5）。
//!
//! 圏外の PC は停止を知らずに訪問を積む。つながった時に S-01 は受理と答えて入れず、未送信からも消える。
//! その後で「もっと早く再開していた」と分かったときに送り直せるよう、**識別子と時刻だけ**を覚える
//! （URL と題名は持たない。中身はブラウザの履歴から読み直す）。
//!
//! 取得はここに在る訪問を**まだ送っていない物**として扱い（帳面から外す）、積み直したら控えからも外す。
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::pause::Span;

const FILE: &str = "not_stored.json";
/// 控えを理由に読み直す間隔の下限。S-01 の答えどうしが食い違ったままでも、送る契機ごとに全件を読まない。
const REREAD_INTERVAL: Duration = Duration::hours(1);

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Entry {
    at: DateTime<Utc>,
    /// 止めていない事になって、読み直しを頼んだ。残っているのは、もうブラウザに無い訪問など（毎日の取得では拾う）
    asked: bool,
}

#[derive(Debug)]
pub struct NotStored {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
    asked_at: Option<DateTime<Utc>>,
}

impl NotStored {
    /// 読めなければ無いものとして始める（失うのは、送り直す手がかりだけ）。
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let entries = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            entries,
            asked_at: None,
        }
    }

    /// 入らなかった訪問を足す。**未送信から消す前に呼ぶ** —— 逆の順だと、間で落ちた時に手がかりが残らない。
    pub fn add(&mut self, visits: Vec<(String, DateTime<Utc>)>) -> anyhow::Result<()> {
        if visits.is_empty() {
            return Ok(());
        }
        for (id, at) in visits {
            self.entries.insert(id, Entry { at, asked: false });
        }
        self.save()
    }

    /// 積み直した訪問を外す。書けなければ、次の起動の後にもう一度送るだけ（S-01 が同じ 1 件に畳む）。
    pub fn queued<'a>(&mut self, ids: impl Iterator<Item = &'a String>) {
        let before = self.entries.len();
        for id in ids {
            self.entries.remove(id);
        }
        if self.entries.len() != before {
            self.save().ok();
        }
    }

    pub fn ids(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
    }

    /// 止めた時間 `spans` を聞いた後に呼ぶ。止めていない事になった訪問があれば真（1 つの訪問につき 1 回、1 時間に 1 回まで）。
    pub fn wants_reread(&mut self, spans: &[Span], now: DateTime<Utc>) -> bool {
        if self
            .asked_at
            .is_some_and(|at| (now - at).abs() < REREAD_INTERVAL)
        {
            return false;
        }
        let mut found = false;
        for entry in self.entries.values_mut() {
            if !entry.asked && !spans.iter().any(|s| s.contains(entry.at)) {
                entry.asked = true;
                found = true;
            }
        }
        if found {
            self.asked_at = Some(now);
            self.save().ok();
        }
        found
    }

    fn save(&self) -> anyhow::Result<()> {
        crate::fsutil::atomic_write(&self.path, &serde_json::to_vec(&self.entries)?)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// もうブラウザに無い訪問が控えに残っても、読み直しを頼むのは 1 回だけ。起動し直しても同じ。
    /// 積み直した訪問は控えから消え、毎日の取得で送り直されない。
    #[test]
    fn pause_history_not_stored_asks_once_and_forgets_the_queued() {
        let dir = tempfile::Builder::new()
            .prefix("ashiato-not-stored-")
            .tempdir()
            .unwrap();
        let t = |h: i64| DateTime::<Utc>::UNIX_EPOCH + Duration::hours(h);
        let mut kept = NotStored::open(dir.path());
        kept.add(vec![("gone".into(), t(5)), ("again".into(), t(6))])
            .unwrap();
        let span = |s, e| Span {
            start_at: t(s),
            end_at: t(e),
        };
        assert!(!kept.wants_reread(&[span(4, 8)], t(10)));
        assert!(kept.wants_reread(&[span(4, 5)], t(11)));
        kept.queued(std::iter::once(&"again".to_owned()));
        for restart in [false, true] {
            if restart {
                kept = NotStored::open(dir.path());
            }
            assert!(!kept.wants_reread(&[span(4, 5)], t(20)), "{restart}");
            assert_eq!(kept.ids(), BTreeSet::from(["gone".to_owned()]));
        }
    }
}
