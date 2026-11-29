// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! ST30 のバックアップ。`st30_media_` は原本と書庫の写しの段（Task 2）。一時の置き場だけを使い、DB は要らない。
#![allow(clippy::unwrap_used)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest as _, Sha256};
use tempfile::TempDir;

use crate::backup::files::{
    copy_files, FileEntry, FilesManifest, FilesStage, Linker, PreviousFull,
};
use crate::backup::plan::SetKind;

/// 原本の置き場・書庫の写しの置き場・組の置き場を持つ一時の場所。
struct Places {
    root: TempDir,
}

/// 取った組（フォルダと目録の断片）。
struct Taken {
    dir: PathBuf,
    manifest: FilesManifest,
}

impl Places {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("media")).unwrap();
        fs::create_dir_all(root.path().join("copies")).unwrap();
        Self { root }
    }

    fn media(&self) -> PathBuf {
        self.root.path().join("media")
    }

    fn copies(&self) -> PathBuf {
        self.root.path().join("copies")
    }

    fn set(&self, name: &str) -> PathBuf {
        self.root.path().join("sets").join(name)
    }

    /// `previous` は 1 つ前の取れた回、`full` は 1 つ前の完全。
    fn try_take(
        &self,
        name: &str,
        kind: SetKind,
        previous: Option<&Taken>,
        full: Option<&Taken>,
        link: Linker,
    ) -> io::Result<Taken> {
        let dir = self.set(name);
        fs::create_dir_all(&dir)?;
        let (media, copies) = (self.media(), self.copies());
        let manifest = copy_files(&FilesStage {
            kind,
            set_dir: &dir,
            media_dir: Some(&media),
            archive_copy_dir: Some(&copies),
            previous: previous.map(|t| &t.manifest),
            previous_full: full.map(|t| PreviousFull {
                dir: &t.dir,
                files: &t.manifest,
            }),
            link,
        })?;
        Ok(Taken { dir, manifest })
    }

    fn full(&self, name: &str, previous: Option<&Taken>) -> Taken {
        self.try_take(name, SetKind::Full, previous, previous, hard_link)
            .unwrap()
    }

    fn incr(&self, name: &str, previous: &Taken) -> Taken {
        self.try_take(name, SetKind::Incremental, Some(previous), None, hard_link)
            .unwrap()
    }
}

fn hard_link(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)
}

fn no_link(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

fn put(root: &Path, rel: &str, body: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn sha(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

fn paths(entries: &[FileEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.path.as_str()).collect()
}

/// フォルダの下の全部のファイルの相対の場所（`/` 区切り・並べ済み）。
fn tree(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path.strip_prefix(root).unwrap();
                out.push(rel.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// ファイルの中身の識別（unix は装置と inode、Windows はファイルの番号）。
#[cfg(unix)]
fn file_id(path: &Path) -> String {
    use std::os::unix::fs::MetadataExt as _;
    let m = fs::metadata(path).unwrap();
    format!("{}:{}", m.dev(), m.ino())
}

#[cfg(windows)]
fn file_id(path: &Path) -> String {
    let out = std::process::Command::new("fsutil")
        .args(["file", "queryFileID"])
        .arg(path)
        .output()
        .unwrap();
    assert!(out.status.success(), "fsutil がファイルの番号を返さない");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

// Scenario: 増分は前の回から増えた原本だけを写す
#[test]
fn st30_media_incremental_copies_only_added() {
    let p = Places::new();
    put(&p.media(), "2026/11/a.jpg", b"aaa");
    let full = p.full("1-full", None);
    put(&p.media(), "2026/11/b.jpg", b"bbbb");
    put(&p.media(), "2026/12/c.jpg", b"ccccc");

    let incr = p.incr("2-incr", &full);

    assert_eq!(
        tree(&incr.dir.join("media")),
        ["2026/11/b.jpg", "2026/12/c.jpg"]
    );
    assert_eq!(
        incr.manifest.media.added,
        [
            FileEntry {
                path: "2026/11/b.jpg".into(),
                size: 4,
                sha256: sha(b"bbbb"),
            },
            FileEntry {
                path: "2026/12/c.jpg".into(),
                size: 5,
                sha256: sha(b"ccccc"),
            },
        ]
    );
    assert!(incr.manifest.media.removed.is_empty());
}

// 増分の次の増分は、1 つ前の増分に対して数える（完全に対してではない）
#[test]
fn st30_media_second_incremental_counts_from_the_previous_set() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"a");
    let full = p.full("1-full", None);
    put(&p.media(), "b.jpg", b"b");
    let first = p.incr("2-incr", &full);
    put(&p.media(), "c.jpg", b"c");

    let second = p.incr("3-incr", &first);

    assert_eq!(paths(&second.manifest.media.added), ["c.jpg"]);
    assert_eq!(
        paths(&second.manifest.media.files),
        ["a.jpg", "b.jpg", "c.jpg"]
    );
}

#[test]
fn st30_media_changed_content_is_added_again() {
    let p = Places::new();
    put(&p.media(), "same-size.jpg", b"old");
    put(&p.media(), "grown.jpg", b"old");
    put(&p.media(), "kept.jpg", b"old");
    let full = p.full("1-full", None);
    put(&p.media(), "same-size.jpg", b"new");
    put(&p.media(), "grown.jpg", b"older");

    let incr = p.incr("2-incr", &full);

    assert_eq!(
        paths(&incr.manifest.media.added),
        ["grown.jpg", "same-size.jpg"]
    );
    assert!(incr.manifest.media.removed.is_empty());
    assert_eq!(
        fs::read(incr.dir.join("media/same-size.jpg")).unwrap(),
        b"new"
    );
}

// Scenario: 前の回から消えた書庫の写しは、増分の目録に消えたファイルとして載る
#[test]
fn st30_media_removed_archive_copy_is_listed() {
    let p = Places::new();
    put(&p.copies(), "ab/abcd", b"kept");
    put(&p.copies(), "cd/cdef", b"gone");
    let full = p.full("1-full", None);
    fs::remove_file(p.copies().join("cd/cdef")).unwrap();

    let incr = p.incr("2-incr", &full);

    assert_eq!(incr.manifest.archive_copy.removed, ["cd/cdef"]);
    assert!(incr.manifest.archive_copy.added.is_empty());
    assert_eq!(paths(&incr.manifest.archive_copy.files), ["ab/abcd"]);
    assert!(incr.manifest.media.removed.is_empty());
}

// Scenario: 毎週の完全は、変わらない原本を前の完全と共有する
#[test]
fn st30_media_full_shares_unchanged_with_previous_full() {
    let p = Places::new();
    put(&p.media(), "2026/11/a.jpg", b"unchanged");
    put(&p.media(), "2026/11/b.jpg", b"before");
    let first = p.full("1-full", None);
    put(&p.media(), "2026/11/b.jpg", b"after!");

    let second = p.full("2-full", Some(&first));

    assert_eq!(
        file_id(&second.dir.join("media/2026/11/a.jpg")),
        file_id(&first.dir.join("media/2026/11/a.jpg"))
    );
    assert_ne!(
        file_id(&second.dir.join("media/2026/11/b.jpg")),
        file_id(&first.dir.join("media/2026/11/b.jpg"))
    );
    // 前の組の中身は書き換わらない
    assert_eq!(
        fs::read(first.dir.join("media/2026/11/b.jpg")).unwrap(),
        b"before"
    );
}

// 共有する元は 1 つ前の**完全**。間に増分があっても同じ
#[test]
fn st30_media_full_shares_with_the_full_across_incrementals() {
    let p = Places::new();
    put(&p.copies(), "ab/abcd", b"copy");
    let first = p.full("1-full", None);
    let incr = p.incr("2-incr", &first);

    let second = p
        .try_take(
            "3-full",
            SetKind::Full,
            Some(&incr),
            Some(&first),
            hard_link,
        )
        .unwrap();

    assert_eq!(
        file_id(&second.dir.join("archive-copy/ab/abcd")),
        file_id(&first.dir.join("archive-copy/ab/abcd"))
    );
    assert!(second.manifest.archive_copy.added.is_empty());
}

// 前の完全の組の中で壊れた原本は共有せず、元の置き場から写し直す
#[test]
fn st30_media_full_does_not_share_a_damaged_copy() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"good");
    let first = p.full("1-full", None);
    fs::write(first.dir.join("media/a.jpg"), b"rot!").unwrap();

    let second = p.full("2-full", Some(&first));

    assert_eq!(fs::read(second.dir.join("media/a.jpg")).unwrap(), b"good");
}

// Scenario: 共有した完全の組だけを読んでも原本が揃う
#[test]
fn st30_media_shared_full_stands_alone() {
    let p = Places::new();
    put(&p.media(), "2026/11/a.jpg", b"original a");
    put(&p.copies(), "ab/abcd", b"archive copy");
    let first = p.full("1-full", None);
    put(&p.media(), "2026/12/b.jpg", b"original b");
    let second = p.full("2-full", Some(&first));

    fs::remove_dir_all(&first.dir).unwrap();

    let listed = [
        ("media", &second.manifest.media),
        ("archive-copy", &second.manifest.archive_copy),
    ];
    let mut count = 0;
    for (sub, manifest) in listed {
        for entry in &manifest.files {
            let body = fs::read(second.dir.join(sub).join(&entry.path)).unwrap();
            assert_eq!(sha(&body), entry.sha256);
            assert_eq!(body.len() as u64, entry.size);
            count += 1;
        }
    }
    assert_eq!(count, 3);
}

// Scenario: 共有できない置き場では、原本を写す
#[test]
fn st30_media_copies_when_linking_is_impossible() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"original");
    let first = p.full("1-full", None);

    let second = p
        .try_take("2-full", SetKind::Full, Some(&first), Some(&first), no_link)
        .unwrap();

    assert_eq!(
        fs::read(second.dir.join("media/a.jpg")).unwrap(),
        b"original"
    );
    assert_ne!(
        file_id(&second.dir.join("media/a.jpg")),
        file_id(&first.dir.join("media/a.jpg"))
    );
    assert_eq!(second.manifest.media.files, first.manifest.media.files);
}

// Scenario: 組の原本の写しは元の原本と中身を共有しない
#[test]
fn st30_media_set_never_shares_with_the_source() {
    let p = Places::new();
    put(&p.media(), "2026/11/a.jpg", b"original");
    put(&p.copies(), "ab/abcd", b"copy");
    let first = p.full("1-full", None);
    let second = p.full("2-full", Some(&first));
    put(&p.media(), "2026/11/b.jpg", b"later");
    let incr = p.incr("3-incr", &second);

    let sources = [
        file_id(&p.media().join("2026/11/a.jpg")),
        file_id(&p.media().join("2026/11/b.jpg")),
        file_id(&p.copies().join("ab/abcd")),
    ];
    let mut checked = 0;
    for set in [&first, &second, &incr] {
        for rel in tree(&set.dir) {
            assert!(!sources.contains(&file_id(&set.dir.join(rel))));
            checked += 1;
        }
    }
    assert_eq!(checked, 5);
}

// Scenario: 書いている途中の原本は写さない
#[test]
fn st30_media_skips_incoming() {
    let p = Places::new();
    put(&p.media(), "2026/11/a.jpg", b"done");
    put(&p.media(), ".incoming/0000.part", b"half");

    let full = p.full("1-full", None);

    assert_eq!(tree(&full.dir), ["media/2026/11/a.jpg"]);
    assert_eq!(paths(&full.manifest.media.files), ["2026/11/a.jpg"]);
}

// 置き場の中のリンクは辿らない（置き場の外の設定のファイルなどを組に入れない）。数は返す
#[cfg(unix)]
#[test]
fn st30_media_does_not_follow_links() {
    let p = Places::new();
    put(p.root.path(), "settings/server.json", b"secret");
    std::os::unix::fs::symlink(p.root.path().join("settings"), p.media().join("dir")).unwrap();
    std::os::unix::fs::symlink(
        p.root.path().join("settings/server.json"),
        p.media().join("file"),
    )
    .unwrap();

    let full = p.full("1-full", None);

    assert!(tree(&full.dir).is_empty());
    assert!(full.manifest.media.files.is_empty());
    assert_eq!(full.manifest.skipped_links, 2);
}

// Scenario: 途中で止まった回の続きは、写し終えた原本を写し直さない
#[test]
fn st30_media_resume_keeps_finished_files() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"first half");
    put(&p.media(), "b.jpg", b"second half");
    let part = p.set("1-full.part");
    // 前の回が a を写し終え、b の途中で止まった形
    put(&part, "media/a.jpg", b"first half");
    put(&part, "media/b.jpg", b"second");
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(part.join("media/a.jpg"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    let before = fs::metadata(part.join("media/a.jpg"))
        .unwrap()
        .modified()
        .unwrap();
    let id = file_id(&part.join("media/a.jpg"));

    let full = p.full("1-full.part", None);

    let after = fs::metadata(part.join("media/a.jpg"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(id, file_id(&part.join("media/a.jpg")));
    assert_eq!(fs::read(part.join("media/b.jpg")).unwrap(), b"second half");
    assert_eq!(paths(&full.manifest.media.files), ["a.jpg", "b.jpg"]);
    assert_eq!(paths(&full.manifest.media.added), ["a.jpg", "b.jpg"]);
}

// 続きの組に残った、目録に載らないファイルは消す（原本の置き場から消えた・前の回で変わらない）
#[test]
fn st30_media_resume_removes_files_outside_the_list() {
    let p = Places::new();
    put(&p.media(), "kept.jpg", b"kept");
    let full = p.full("1-full", None);
    put(&p.media(), "new.jpg", b"new");
    let part = p.set("2-incr.part");
    put(&part, "media/kept.jpg", b"kept");
    put(&part, "archive-copy/ab/gone", b"gone");

    p.incr("2-incr.part", &full);

    assert_eq!(tree(&part), ["media/new.jpg"]);
}

// 続きの組の途中のファイルが前の完全と中身を共有していても、前の完全は書き換えない
#[test]
fn st30_media_resume_never_writes_through_a_shared_file() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"before");
    let first = p.full("1-full", None);
    let part = p.set("2-full.part");
    fs::create_dir_all(part.join("media")).unwrap();
    fs::hard_link(first.dir.join("media/a.jpg"), part.join("media/a.jpg")).unwrap();
    put(&p.media(), "a.jpg", b"after!");

    p.full("2-full.part", Some(&first));

    assert_eq!(fs::read(first.dir.join("media/a.jpg")).unwrap(), b"before");
    assert_eq!(fs::read(part.join("media/a.jpg")).unwrap(), b"after!");
}

// 前の回に原本があった置き場が見えなくなったら、全部消えたとは数えず失敗にする
#[test]
fn st30_media_missing_place_with_history_is_an_error() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"a");
    let full = p.full("1-full", None);
    fs::remove_dir_all(p.media()).unwrap();

    let got = p.try_take("2-incr", SetKind::Incremental, Some(&full), None, hard_link);

    assert_eq!(got.err().map(|e| e.kind()), Some(io::ErrorKind::NotFound));
}

// まだ 1 つも写しの無い置き場（作られていない）は空として取れる
#[test]
fn st30_media_never_created_place_is_empty() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"a");
    fs::remove_dir_all(p.copies()).unwrap();

    let first = p.full("1-full", None);
    let second = p.full("2-full", Some(&first));

    assert!(second.manifest.archive_copy.files.is_empty());
    assert_eq!(paths(&second.manifest.media.files), ["a.jpg"]);
}

#[test]
fn st30_media_manifest_round_trips_as_json() {
    let p = Places::new();
    put(&p.media(), "2026/11/写真.jpg", b"a");
    let full = p.full("1-full", None);

    let text = serde_json::to_string(&full.manifest).unwrap();

    assert_eq!(
        serde_json::from_str::<FilesManifest>(&text).unwrap(),
        full.manifest
    );
}

// 組に作るファイルとフォルダは持ち主だけが読める（原本は撮影位置と時刻を持つ）
#[cfg(unix)]
#[test]
fn st30_media_set_is_private() {
    use std::os::unix::fs::PermissionsExt as _;
    let p = Places::new();
    put(&p.media(), "2026/a.jpg", b"a");

    let full = p.full("1-full", None);

    let mode = |rel: &str| {
        fs::metadata(full.dir.join(rel))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(mode("media/2026/a.jpg"), 0o600);
    assert_eq!(mode("media/2026"), 0o700);
    assert_eq!(mode("media"), 0o700);
}

/// 組を書く段（Task 3）。テスト用 DB（今の WAL の位置を読む）と、偽の `pg_basebackup` / `pg_verifybackup` を使う。
#[cfg(unix)]
mod run {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ashiato_build_stamp::Channel;
    use chrono::{DateTime, TimeDelta, Utc};
    use tempfile::TempDir;

    use super::{paths, put, sha, tree};
    use crate::backup::plan::SetKind;
    use crate::backup::run::{
        read_status, run_once, scan_sets, BackupConfig, CompletedSet, FailureReason, StatusRecord,
    };
    use crate::purge_compaction::Clock;

    const ROLE_PASSWORD: &str = "backup-role-pw-4f1c9a7e2d8b";
    /// 設定のファイルにある秘密の値（どれも試験の作り物）。
    const SECRETS: [&str; 5] = [
        ROLE_PASSWORD,
        "app-db-pw-0b6e55d1c3a9",
        "api-token-7d2f90ab61c4e8",
        "web-verifier-93ac17fe04",
        "owner-db-pw-5e8d2b41f7a6",
    ];

    /// 状態の置き場（設定・書き出し・退避・取り込み待ち・原本）と偽の道具を持つ一時の場所。
    struct Site {
        root: TempDir,
        pool: sqlx::PgPool,
        now: Arc<Mutex<DateTime<Utc>>>,
    }

    impl Site {
        async fn new() -> Self {
            let site = Self {
                root: TempDir::new().unwrap(),
                pool: crate::testdb::pool().await,
                now: Arc::new(Mutex::new(
                    "2026-11-29T17:00:00Z".parse::<DateTime<Utc>>().unwrap(),
                )),
            };
            for dir in ["tools", "state/media", "state/archive-copies"] {
                fs::create_dir_all(site.path(dir)).unwrap();
            }
            for tool in ["pg_basebackup", "pg_verifybackup"] {
                // 台本を試験のたびに書くと、並走する試験の fork と重なって「Text file busy」になる
                let script = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("testdata/st30/fake_{tool}.sh"));
                std::os::unix::fs::symlink(script, site.path("tools").join(tool)).unwrap();
            }
            site
        }

        fn path(&self, rel: &str) -> PathBuf {
            self.root.path().join(rel)
        }

        fn tool_file(&self, name: &str, body: &str) {
            fs::write(self.path("tools").join(name), body).unwrap();
        }

        fn calls(&self, tool: &str) -> Vec<String> {
            fs::read_to_string(self.path("tools/calls"))
                .unwrap_or_default()
                .lines()
                .filter(|l| l.starts_with(&format!("{tool} ")))
                .map(str::to_owned)
                .collect()
        }

        /// 設定のファイル（`server.json`）の中身。
        fn settings(&self) -> BTreeMap<String, String> {
            let url = |role: &str, pw: &str| {
                let scheme = "postgres";
                format!("{scheme}://{role}:{pw}@127.0.0.1:5999/ashiato")
            };
            let tool = |name: &str| self.path("tools").join(name).display().to_string();
            let state = |rel: &str| self.path("state").join(rel).display().to_string();
            BTreeMap::from(
                [
                    ("ASHIATO_STATE_DIR", state("")),
                    ("DATABASE_URL", url("ashiato_app", SECRETS[1])),
                    ("API_TOKEN", SECRETS[2].to_owned()),
                    ("WEB_PASSWORD_VERIFIER", SECRETS[3].to_owned()),
                    ("ASHIATO_BACKUP_ROLE_PASSWORD", ROLE_PASSWORD.to_owned()),
                    ("ASHIATO_MEDIA_DIR", state("media")),
                    ("ASHIATO_ARCHIVE_COPY_DIR", state("archive-copies")),
                    ("ASHIATO_EXPORT_DIR", state("export")),
                    ("ASHIATO_INBOX_DIR", state("inbox")),
                    ("PG_BASEBACKUP", tool("pg_basebackup")),
                    ("PG_VERIFYBACKUP", tool("pg_verifybackup")),
                ]
                .map(|(k, v)| (k.to_owned(), v)),
            )
        }

        fn config(&self) -> BackupConfig {
            BackupConfig::from_values(Channel::Official, &self.settings()).unwrap()
        }

        fn clock(&self) -> Clock {
            let now = self.now.clone();
            Arc::new(move || *now.lock().unwrap())
        }

        /// 1 日進めて 1 回取る。
        async fn take(&self, kind: SetKind) -> Result<CompletedSet, FailureReason> {
            *self.now.lock().unwrap() += TimeDelta::days(1);
            run_once(&self.pool, &self.config(), kind, &self.clock()).await
        }

        async fn taken(&self, kind: SetKind) -> CompletedSet {
            self.take(kind).await.unwrap()
        }

        fn status(&self) -> StatusRecord {
            read_status(&self.config())
        }

        fn sets_dir(&self) -> PathBuf {
            self.path("state/backups/sets")
        }

        /// 置き場の直下の名前（並べ済み）。
        fn folders(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.sets_dir())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        fn set_dir(&self, set: &CompletedSet) -> PathBuf {
            self.sets_dir().join(set.name.as_str())
        }

        fn marker(&self) -> PathBuf {
            self.path("state/backups/restored")
        }

        /// 原本の段の手前で止めたまま、その回を打ち切る（サーバが落ちた形）。
        async fn take_and_crash(&self) {
            *self.now.lock().unwrap() += TimeDelta::days(1);
            let pause = self.path("pause");
            let mut settings = self.settings();
            settings.insert(
                "ASHIATO_SERVER_TEST_BACKUP_PAUSE".to_owned(),
                pause.display().to_string(),
            );
            let config = BackupConfig::from_values(Channel::Official, &settings).unwrap();
            let (pool, clock) = (self.pool.clone(), self.clock());
            let round = tokio::spawn(async move {
                run_once(&pool, &config, SetKind::Incremental, &clock).await
            });
            tokio::time::timeout(Duration::from_secs(30), async {
                while !pause.exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("組を書く途中で止まらない");
            round.abort();
            assert!(round.await.unwrap_err().is_cancelled());
            fs::remove_file(pause).unwrap();
        }
    }

    /// 組のフォルダの中の全部のファイルの中身。
    fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
        tree(dir)
            .into_iter()
            .map(|rel| {
                let body = fs::read(dir.join(&rel)).unwrap();
                (rel, body)
            })
            .collect()
    }

    // Scenario: 前の回の目録が読めなければ、平日でも完全を取る
    #[tokio::test]
    async fn st30_run_unreadable_previous_manifest_takes_full() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        let previous = site.taken(SetKind::Incremental).await;
        assert_eq!(previous.manifest.kind, SetKind::Incremental);
        fs::write(site.set_dir(&previous).join("manifest.json"), b"{broken").unwrap();

        let next = site.taken(SetKind::Incremental).await;

        assert_eq!(next.manifest.kind, SetKind::Full);
        assert_eq!(next.manifest.depends_on, None);
        assert!(next.manifest.seq > previous.manifest.seq);
        // 読めない目録の組は「目録の無い組」ではないので消さない
        assert!(site.set_dir(&previous).is_dir());
        // 完全を取り直した後は増分に戻る
        let after = site.taken(SetKind::Incremental).await;
        assert_eq!(after.manifest.kind, SetKind::Incremental);
    }

    #[tokio::test]
    async fn st30_run_unreadable_previous_database_manifest_takes_full() {
        let site = Site::new().await;
        let full = site.taken(SetKind::Full).await;
        fs::write(site.set_dir(&full).join("db/backup_manifest"), b"{}").unwrap();

        assert_eq!(
            site.taken(SetKind::Incremental).await.manifest.kind,
            SetKind::Full
        );
    }

    #[tokio::test]
    async fn st30_run_missing_ancestor_of_the_previous_set_takes_full() {
        let site = Site::new().await;
        let full = site.taken(SetKind::Full).await;
        site.taken(SetKind::Incremental).await;
        site.taken(SetKind::Incremental).await;
        fs::remove_dir_all(site.set_dir(&full)).unwrap();

        assert_eq!(
            site.taken(SetKind::Incremental).await.manifest.kind,
            SetKind::Full
        );
    }

    // Scenario: DB の変更の要約が前の回まで届いていなければ、完全を取る
    #[tokio::test]
    async fn st30_run_missing_summaries_take_full_in_the_same_round() {
        let site = Site::new().await;
        let first = site.taken(SetKind::Full).await;
        site.tool_file("mode", "no-summaries");

        let next = site.taken(SetKind::Incremental).await;

        assert_eq!(next.manifest.kind, SetKind::Full);
        assert!(next.name.as_str().ends_with("-full"));
        assert_eq!(next.manifest.depends_on, None);
        assert_eq!(site.status().last_failure, None);
        assert_eq!(
            site.folders(),
            [first.name.as_str(), next.name.as_str()],
            "断られた増分の書きかけが残っている"
        );
        let calls = site.calls("pg_basebackup");
        assert_eq!(calls.len(), 3);
        assert!(calls[1].contains("--incremental=") && !calls[2].contains("--incremental="));
    }

    #[tokio::test]
    async fn st30_run_failed_copy_is_recorded_and_the_set_is_not_counted() {
        let site = Site::new().await;
        let first = site.taken(SetKind::Full).await;
        site.tool_file("mode", "copy-fail");

        let failed = site.take(SetKind::Incremental).await;

        assert_eq!(failed.unwrap_err(), FailureReason::DbCopyFailed);
        let status = site.status();
        let failure = status.last_failure.unwrap();
        assert_eq!(failure.reason, FailureReason::DbCopyFailed);
        assert_eq!(failure.at, *site.now.lock().unwrap());
        assert_eq!(status.last_success.unwrap().name, first.name.as_str());
        let scan = scan_sets(&site.sets_dir()).unwrap();
        assert_eq!(scan.sets.len(), 1);
    }

    // Scenario: DB の写しの確かめが通らなかった回の次は、完全を取る
    #[tokio::test]
    async fn st30_run_after_a_failed_verification_takes_full() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        site.tool_file("mode", "verify-fail");
        assert_eq!(
            site.take(SetKind::Incremental).await.unwrap_err(),
            FailureReason::VerifyFailed
        );
        assert_eq!(
            site.status().last_failure.unwrap().reason,
            FailureReason::VerifyFailed
        );
        // 次の回が別の理由で落ちても、その次はまだ完全
        site.tool_file("mode", "copy-fail");
        assert!(site.take(SetKind::Incremental).await.is_err());
        site.tool_file("mode", "ok");

        let next = site.taken(SetKind::Incremental).await;

        assert_eq!(next.manifest.kind, SetKind::Full);
        assert_eq!(
            site.taken(SetKind::Incremental).await.manifest.kind,
            SetKind::Incremental
        );
    }

    // Scenario: 組の目録は、依る組と増えた・消えたファイルを持つ
    #[tokio::test]
    async fn st30_run_manifest_names_the_parent_and_the_changes() {
        let site = Site::new().await;
        put(&site.path("state/media"), "2026/a.jpg", b"a");
        put(&site.path("state/archive-copies"), "gone.zip", b"z");
        let full = site.taken(SetKind::Full).await;
        put(&site.path("state/media"), "2026/b.jpg", b"bb");
        fs::remove_file(site.path("state/archive-copies/gone.zip")).unwrap();

        let incr = site.taken(SetKind::Incremental).await;

        let dir = site.set_dir(&incr);
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(json["kind"], "incremental");
        assert_eq!(json["depends_on"], full.name.as_str());
        assert_eq!(json["seq"], full.manifest.seq + 1);
        assert_eq!(
            json["taken_at"]
                .as_str()
                .unwrap()
                .parse::<DateTime<Utc>>()
                .unwrap(),
            *site.now.lock().unwrap()
        );
        assert_eq!(
            json["db_manifest_sha256"],
            sha(&fs::read(dir.join("db/backup_manifest")).unwrap())
        );
        assert_eq!(json["media"]["added"][0]["path"], "2026/b.jpg");
        assert_eq!(json["media"]["added"][0]["size"], 2);
        assert_eq!(json["media"]["added"][0]["sha256"], sha(b"bb"));
        assert_eq!(json["archive_copy"]["removed"][0], "gone.zip");
        assert_eq!(paths(&incr.manifest.files.media.added), ["2026/b.jpg"]);
        let parent = site.set_dir(&full).join("db").join("backup_manifest");
        let calls = site.calls("pg_basebackup");
        assert!(calls[1].contains(&format!("--incremental={}", parent.display())));
        assert!(!dir.with_extension("part").exists());
        let status = site.status().last_success.unwrap();
        assert_eq!(
            (status.name.as_str(), status.seq, status.kind),
            (incr.name.as_str(), incr.manifest.seq, SetKind::Incremental)
        );
    }

    #[tokio::test]
    async fn st30_run_database_copy_uses_the_fixed_arguments() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;

        let part = site.sets_dir().join("20261130T170000Z-full.part");
        let db = part.join("db").display().to_string();
        assert_eq!(
            site.calls("pg_basebackup"),
            [format!(
                "pg_basebackup --no-password -h 127.0.0.1 -p 5999 -U ashiato_backup -D {db} \
                 -c fast -X stream --manifest-checksums=SHA256"
            )]
        );
        assert_eq!(
            site.calls("pg_verifybackup"),
            [format!("pg_verifybackup {db}")]
        );
    }

    #[tokio::test]
    async fn st30_run_password_goes_by_the_environment_not_by_arguments() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        site.taken(SetKind::Incremental).await;

        assert_eq!(
            fs::read_to_string(site.path("tools/pgpassword")).unwrap(),
            ROLE_PASSWORD
        );
        let calls = fs::read_to_string(site.path("tools/calls")).unwrap();
        for secret in SECRETS {
            assert!(!calls.contains(secret), "合言葉が引数に載っている");
        }
        assert!(
            !site.path("tools/pgpassword_leak").exists(),
            "合言葉の要らない道具にも渡している"
        );
        assert!(!format!("{:?}", site.config()).contains(ROLE_PASSWORD));
    }

    #[tokio::test]
    async fn st30_run_files_are_copied_after_the_database() {
        let site = Site::new().await;
        let during = site.path("state/media/during-db.bin");
        site.tool_file("during", &during.display().to_string());

        let set = site.taken(SetKind::Full).await;

        assert_eq!(paths(&set.manifest.files.media.added), ["during-db.bin"]);
        assert!(site.set_dir(&set).join("media/during-db.bin").is_file());
    }

    // Scenario: 途中で止まった組は取れた回に数えない
    #[tokio::test]
    async fn st30_run_interrupted_set_is_not_counted() {
        let site = Site::new().await;
        let first = site.taken(SetKind::Full).await;
        let before = site.status();

        site.take_and_crash().await;

        assert!(
            site.folders().iter().any(|n| n.ends_with(".part")),
            "目録の無い組が残っていない"
        );
        assert_eq!(site.status(), before);
        assert_eq!(before.last_success.unwrap().name, first.name.as_str());
        let scan = scan_sets(&site.sets_dir()).unwrap();
        let names: Vec<&str> = scan.sets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [first.name.as_str()]);
    }

    // Scenario: 次の回が目録の無い組を片付ける
    #[tokio::test]
    async fn st30_run_next_round_removes_sets_without_a_manifest() {
        let site = Site::new().await;
        let first = site.taken(SetKind::Full).await;
        site.take_and_crash().await;
        // `.part` を外した後に目録が無いもの・目録を書いた後に名前を替える前のものも数えない
        put(&site.sets_dir(), "20260101T000000Z-full/db/x", b"x");
        put(
            &site.sets_dir(),
            "20260102T000000Z-incr.part/manifest.json",
            b"{}",
        );
        // 組の名前でないものには触らない
        put(&site.sets_dir(), "memo/keep.txt", b"k");

        let next = site.taken(SetKind::Incremental).await;

        assert_eq!(
            site.folders(),
            [first.name.as_str(), next.name.as_str(), "memo"]
        );
    }

    #[tokio::test]
    async fn st30_run_files_left_by_an_interrupted_round_are_taken_over() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        let left = site.sets_dir().join("20260101T000000Z-full.part");
        put(&left, "media/a.jpg", b"a");
        put(&left, "media/stale.jpg", b"s");
        put(&left, "db/old", b"old");
        let long_ago = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(left.join("media/a.jpg"))
            .unwrap()
            .set_modified(long_ago)
            .unwrap();

        let set = site.taken(SetKind::Full).await;

        let dir = site.set_dir(&set);
        assert_eq!(
            tree(&dir),
            ["db/backup_manifest", "manifest.json", "media/a.jpg"]
        );
        assert_eq!(
            fs::metadata(dir.join("media/a.jpg"))
                .unwrap()
                .modified()
                .unwrap(),
            long_ago,
            "写し終えた原本を写し直した"
        );
        assert!(!left.exists());
    }

    // Scenario: 組に書き出しと退避と取り込み待ちと設定のファイルが無い
    #[tokio::test]
    async fn st30_run_set_has_no_exports_dumps_inbox_or_settings() {
        let site = Site::new().await;
        let state = site.path("state");
        let excluded = [
            "export/ashiato-export.zip",
            "backups/pre-migrate/pre-migrate-1.dump",
            "inbox/takeout.zip",
            "settings/server.json",
            "settings/owner.json",
        ];
        for rel in excluded {
            put(&state, rel, rel.as_bytes());
        }
        put(&state, "media/a.jpg", b"a");

        let set = site.taken(SetKind::Full).await;

        let files = tree(&site.set_dir(&set));
        assert!(files.iter().any(|f| f == "media/a.jpg"));
        for rel in excluded {
            let name = rel.rsplit('/').next().unwrap();
            assert!(
                !files.iter().any(|f| f.ends_with(name)),
                "組に {name} がある"
            );
        }
    }

    // Scenario: 組に設定のファイルの合言葉の値が無い
    #[tokio::test]
    async fn st30_run_set_has_no_password_from_the_settings() {
        let site = Site::new().await;
        let state = site.path("state");
        put(
            &state,
            "settings/server.json",
            serde_json::to_string(&site.settings()).unwrap().as_bytes(),
        );
        put(&state, "settings/owner.json", SECRETS[4].as_bytes());
        put(&state, "media/a.jpg", b"a");

        let set = site.taken(SetKind::Full).await;

        let files = contents(&site.set_dir(&set));
        assert!(files.len() >= 3);
        for (rel, body) in files {
            for secret in SECRETS {
                assert!(
                    !body.windows(secret.len()).any(|w| w == secret.as_bytes()),
                    "{rel} に合言葉の値がある"
                );
            }
        }
    }

    #[tokio::test]
    async fn st30_run_restored_mark_takes_full_and_is_removed_after_success() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        fs::write(site.marker(), b"").unwrap();
        site.tool_file("mode", "copy-fail");
        assert!(site.take(SetKind::Incremental).await.is_err());
        assert!(site.marker().exists(), "取れていないのに印を消した");
        site.tool_file("mode", "ok");

        let next = site.taken(SetKind::Incremental).await;

        assert_eq!(next.manifest.kind, SetKind::Full);
        assert!(!site.marker().exists());
    }

    #[tokio::test]
    async fn st30_run_database_position_behind_the_previous_set_takes_full() {
        let site = Site::new().await;
        site.tool_file("end_lsn", "FFFFFFFF/0");
        site.taken(SetKind::Full).await;

        assert_eq!(
            site.taken(SetKind::Incremental).await.manifest.kind,
            SetKind::Full
        );
    }

    #[tokio::test]
    async fn st30_run_two_sets_in_the_same_second_get_different_names() {
        let site = Site::new().await;
        let (config, clock) = (site.config(), site.clock());
        let first = run_once(&site.pool, &config, SetKind::Full, &clock)
            .await
            .unwrap();

        let second = run_once(&site.pool, &config, SetKind::Full, &clock)
            .await
            .unwrap();

        assert_ne!(first.name, second.name);
        assert_eq!(scan_sets(&site.sets_dir()).unwrap().sets.len(), 2);
    }

    #[tokio::test]
    async fn st30_run_unwritable_place_of_originals_is_recorded() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        site.taken(SetKind::Full).await;
        fs::remove_dir_all(site.path("state/media")).unwrap();

        assert_eq!(
            site.take(SetKind::Incremental).await.unwrap_err(),
            FailureReason::MediaCopyFailed
        );
    }

    #[test]
    fn st30_run_settings_pick_the_places_of_each_channel() {
        let base = BTreeMap::from([
            ("DATABASE_URL".to_owned(), {
                let scheme = "postgres";
                format!("{scheme}://a@127.0.0.1:5432/ashiato")
            }),
            ("ASHIATO_STATE_DIR".to_owned(), "/srv/ashiato".to_owned()),
        ]);
        let official = BackupConfig::from_values(Channel::Official, &base).unwrap();
        let dev = BackupConfig::from_values(Channel::Dev, &base).unwrap();
        assert_eq!(official.sets_dir, Path::new("/srv/ashiato/backups/sets"));
        assert_eq!(dev.sets_dir, Path::new("/srv/ashiato/backups/sets-dev"));
        assert_eq!(
            official.status_file(),
            Path::new("/srv/ashiato/backups/status.json")
        );
        assert_eq!(
            dev.status_file(),
            Path::new("/srv/ashiato/backups/status-dev.json")
        );
        assert_eq!(
            dev.restored_mark(),
            Path::new("/srv/ashiato/backups/restored-dev")
        );
        assert_eq!(official.pg_basebackup, Path::new("pg_basebackup"));

        let mut service = base.clone();
        service.remove("ASHIATO_STATE_DIR");
        service.insert("ASHIATO_SERVICE_MODE".to_owned(), "1".to_owned());
        service.insert(
            "ASHIATO_SETTINGS_PATH".to_owned(),
            "/data/ashiato/settings/server.json".to_owned(),
        );
        let installed = BackupConfig::from_values(Channel::Official, &service).unwrap();
        assert_eq!(installed.sets_dir, Path::new("/data/ashiato/backups/sets"));
        // 配った形の道具は同梱の場所から（サーバの実行ファイルの隣の pgsql）
        assert!(installed.pg_basebackup.is_absolute());
        assert!(installed
            .pg_basebackup
            .parent()
            .unwrap()
            .ends_with("pgsql/bin"));

        let mut relative = base;
        relative.insert("ASHIATO_BACKUP_DIR".to_owned(), "sets".to_owned());
        assert!(BackupConfig::from_values(Channel::Official, &relative).is_err());
    }
}
