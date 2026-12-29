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

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    visits: BTreeMap<String, Entry>,
    /// 控えを読めなかったことがあれば、その後に全部を送り直したプロファイル。どの訪問が入らなかったか分からないので、
    /// ここに無いプロファイルは次に読めた時に 1 回だけ全部を送る（S-01 が同じ 1 件に畳む）
    lost: Option<BTreeSet<String>>,
    /// 止めていない事になって読み直す時間の、いちばん早い時刻。読み切れたら消す。止める時間の答えは先に置き場へ
    /// 書かれるので、ここに残さないと、読み直す前に起動し直した時に手がかりが無くなる
    #[serde(default)]
    owed: Option<DateTime<Utc>>,
}

/// 取得に渡す写し。
#[derive(Debug, Clone, Default)]
pub struct Unsent {
    ids: BTreeSet<String>,
    lost: Option<BTreeSet<String>>,
}

impl Unsent {
    /// `profile` の訪問 `id` を、まだ送っていない物として扱うか。
    pub fn contains(&self, profile: &str, id: &str) -> bool {
        self.ids.contains(id)
            || self
                .lost
                .as_ref()
                .is_some_and(|sent| !sent.contains(profile))
    }
}

#[derive(Debug)]
pub struct NotStored {
    path: PathBuf,
    stored: Stored,
    asked_at: Option<DateTime<Utc>>,
}

impl NotStored {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let lost = || Stored {
            lost: Some(BTreeSet::new()),
            ..Stored::default()
        };
        let stored = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| lost()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
            Err(_) => lost(),
        };
        Self {
            path,
            stored,
            asked_at: None,
        }
    }

    /// 入らなかった訪問を足す。**未送信から消す前に呼ぶ** —— 逆の順だと、間で落ちた時に手がかりが残らない。
    pub fn add(&mut self, visits: Vec<(String, DateTime<Utc>)>) -> anyhow::Result<()> {
        if visits.is_empty() {
            return Ok(());
        }
        for (id, at) in visits {
            self.stored.visits.insert(id, Entry { at, asked: false });
        }
        self.save()
    }

    pub fn owed(&self) -> Option<DateTime<Utc>> {
        self.stored.owed
    }

    /// `from` からの読み直しを覚える。書けなくても、このプロセスの間は覚えている。
    pub fn owe(&mut self, from: DateTime<Utc>) {
        self.stored.owed = Some(self.stored.owed.map_or(from, |at| at.min(from)));
        self.save().ok();
    }

    /// 覚えていた読み直しが済んだ。
    pub fn settled(&mut self) {
        self.stored.owed = None;
        self.save().ok();
    }

    /// 積み直した訪問を外す。書けなければ、次の起動の後にもう一度送るだけ（S-01 が同じ 1 件に畳む）。
    pub fn queued<'a>(&mut self, ids: impl Iterator<Item = &'a String>) {
        let before = self.stored.visits.len();
        for id in ids {
            self.stored.visits.remove(id);
        }
        if self.stored.visits.len() != before {
            self.save().ok();
        }
    }

    pub fn unsent(&self) -> Unsent {
        Unsent {
            ids: self.stored.visits.keys().cloned().collect(),
            lost: self.stored.lost.clone(),
        }
    }

    /// 取得が帳面まで書き終わった。[`Self::wants_reread`] の印はここで初めて残す —— 頼んだ直後に落ちても、
    /// 起動し直した後にもう一度頼む。`profiles` は、その取得で読めたプロファイル。
    pub fn fetched(&mut self, profiles: impl Iterator<Item = String>) {
        let mut changed = self.stored.visits.values().any(|e| e.asked);
        if let Some(sent) = &mut self.stored.lost {
            for profile in profiles {
                changed |= sent.insert(profile);
            }
        }
        if changed {
            self.save().ok();
        }
    }

    /// 止めた時間 `spans` を聞いた後に呼ぶ。止めていない事になった訪問があれば、そのいちばん早い時刻（1 つの訪問につき 1 回、1 時間に 1 回まで）。
    pub fn wants_reread(&mut self, spans: &[Span], now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        if self
            .asked_at
            .is_some_and(|at| (now - at).abs() < REREAD_INTERVAL)
        {
            return None;
        }
        let mut found: Option<DateTime<Utc>> = None;
        for entry in self.stored.visits.values_mut() {
            if !entry.asked && !spans.iter().any(|s| s.contains(entry.at)) {
                entry.asked = true;
                found = Some(found.map_or(entry.at, |at| at.min(entry.at)));
            }
        }
        if found.is_some() {
            self.asked_at = Some(now);
        }
        found
    }

    fn save(&self) -> anyhow::Result<()> {
        crate::fsutil::atomic_write(&self.path, &serde_json::to_vec(&self.stored)?)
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
        assert!(!kept.unsent().contains("p", "gone"));
        kept.add(vec![("gone".into(), t(5)), ("again".into(), t(6))])
            .unwrap();
        let span = |s, e| Span {
            start_at: t(s),
            end_at: t(e),
        };
        assert_eq!(kept.wants_reread(&[span(4, 8)], t(10)), None);
        assert_eq!(kept.wants_reread(&[span(4, 5)], t(11)), Some(t(5)));
        // 読み直す前に落ちたら、起動し直した後にもう一度頼む
        kept = NotStored::open(dir.path());
        assert_eq!(kept.wants_reread(&[span(4, 5)], t(12)), Some(t(5)));
        kept.fetched(std::iter::empty());
        kept.queued(std::iter::once(&"again".to_owned()));
        for restart in [false, true] {
            if restart {
                kept = NotStored::open(dir.path());
            }
            assert_eq!(kept.wants_reread(&[span(4, 5)], t(20)), None, "{restart}");
            assert!(kept.unsent().contains("p", "gone") && !kept.unsent().contains("p", "again"));
        }
    }
}
