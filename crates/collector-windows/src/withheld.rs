// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 送らない印の付いた記録の覚え（CH35 / design D17）。OS に依らない。
//!
//! 送る係の印はメモリだけ（CH34）で、起動し直すと消えて数回は 1 件ずつ送り直される。印だけで
//! 生存信号の「最も古い未送信」から外すと、その間だけ古い記録が時刻に入る。外す集合を `withheld.json`
//! （`setup-state.json` と同じ置き場）に残し、起動をまたいで時刻から外し続ける。
//! 送る係の印と送り直しは変えない。通知を出せたか・知らせ係があるかには依らない。
//!
//! 読めない・書けないときは印だけ・メモリだけで続け、ログ `withheld_state_unwritable` を出す（収集は止めない）。
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::fsutil;
use crate::telemetry;

/// 覚えの中身（外す記録の識別子）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    ids: BTreeSet<uuid::Uuid>,
}

/// 外す記録の覚え。
#[derive(Debug)]
pub struct WithheldMemory {
    path: PathBuf,
    ids: BTreeSet<uuid::Uuid>,
}

impl WithheldMemory {
    /// 開く。無ければ空。読めないときは空で始めてログを 1 行出す。
    pub fn open(state_dir: &std::path::Path, log: &mut dyn FnMut(String)) -> Self {
        let path = state_dir.join("withheld.json");
        let ids = match std::fs::read_to_string(&path) {
            Ok(s) => match serde_json::from_str::<State>(&s) {
                Ok(st) => st.ids,
                Err(_) => {
                    log(unwritable_line());
                    BTreeSet::new()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
            Err(_) => {
                log(unwritable_line());
                BTreeSet::new()
            }
        };
        Self { path, ids }
    }

    /// 時刻から外す記録 = 覚え ∪ いまの印。
    pub fn withheld(&self, marks: &[uuid::Uuid]) -> HashSet<uuid::Uuid> {
        self.ids.iter().chain(marks.iter()).copied().collect()
    }

    /// 送る周期の最後で更新する: （覚え ∩ まだ未送信にある記録）∪ いまの印。変わったときだけ書く。
    /// 書けなくてもメモリには持つ。
    pub fn update(
        &mut self,
        marks: &[uuid::Uuid],
        pending: &HashSet<uuid::Uuid>,
        log: &mut dyn FnMut(String),
    ) {
        let next: BTreeSet<uuid::Uuid> = self
            .ids
            .iter()
            .filter(|id| pending.contains(id))
            .chain(marks.iter())
            .copied()
            .collect();
        if next == self.ids {
            return;
        }
        self.ids = next;
        let written = serde_json::to_vec(&State {
            ids: self.ids.clone(),
        })
        .map_err(anyhow::Error::from)
        .and_then(|b| fsutil::atomic_write(&self.path, &b));
        if written.is_err() {
            log(unwritable_line());
        }
    }
}

fn unwritable_line() -> String {
    telemetry::line("withheld_state_unwritable", None, None, None)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("ashiato-withheld-")
            .tempdir()
            .unwrap()
    }

    fn open(d: &std::path::Path) -> (WithheldMemory, Vec<String>) {
        let mut logs = Vec::new();
        let m = WithheldMemory::open(d, &mut |l| logs.push(l));
        (m, logs)
    }

    #[test]
    fn ch35_pc_hb_update_writes_marks_and_drops_sent_records() {
        let d = dir();
        let (mut m, _) = open(d.path());
        let (a, b) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        let mut log = |_: String| {};
        m.update(&[a, b], &HashSet::from([a, b]), &mut log);
        let (m2, _) = open(d.path());
        assert_eq!(m2.withheld(&[]), HashSet::from([a, b]));
        // b は送れて未送信から無くなり、印も外れた → 覚えから消える
        m.update(&[a], &HashSet::from([a]), &mut log);
        let (m3, _) = open(d.path());
        assert_eq!(m3.withheld(&[]), HashSet::from([a]));
    }

    #[test]
    fn ch35_pc_hb_update_logs_when_unwritable_and_keeps_in_memory() {
        let d = dir();
        // 置き換え先が空でないフォルダだと書けない
        let blocked = d.path().join("withheld.json");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        let (mut m, _) = open(d.path());
        let a = uuid::Uuid::new_v4();
        let mut logs = Vec::new();
        m.update(&[a], &HashSet::from([a]), &mut |l| logs.push(l));
        assert!(logs.iter().any(|l| l.contains("withheld_state_unwritable")));
        assert_eq!(m.withheld(&[]), HashSet::from([a]));
    }
}
