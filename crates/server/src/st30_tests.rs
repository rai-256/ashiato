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

/// 来ない停止の知らせ。サービスの知らせはプロセスに 1 つで、ほかの試験が立てる。
static NEVER_STOPS: crate::service::StopSignal = crate::service::StopSignal::new();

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
            stop: &NEVER_STOPS,
            encryption: None,
            previous_full_fingerprint: None,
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

// code.md R23: サーバが止まる知らせが来たら、写す段は途中でやめる
#[test]
fn st30_media_stops_when_the_server_stops() {
    let p = Places::new();
    put(&p.media(), "a.jpg", b"a");
    let stop = crate::service::StopSignal::new();
    let (media, dir) = (p.media(), p.set("1-full.part"));
    let stage = FilesStage {
        kind: SetKind::Full,
        set_dir: &dir,
        media_dir: Some(&media),
        archive_copy_dir: None,
        previous: None,
        previous_full: None,
        link: hard_link,
        stop: &stop,
        encryption: None,
        previous_full_fingerprint: None,
    };
    assert!(copy_files(&stage).is_ok());
    stop.request();
    assert!(copy_files(&stage).is_err());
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

// code.md R10: 名前が UTF-8 でないファイルが 1 つあっても回の全部を失敗にせず、そのファイルだけを写さずに数える
#[cfg(unix)]
#[test]
fn st30_media_name_that_is_not_utf8_is_skipped_and_counted() {
    use std::os::unix::ffi::OsStrExt as _;
    let p = Places::new();
    put(&p.media(), "a.jpg", b"kept");
    let odd = std::ffi::OsStr::from_bytes(b"bad-\xff.jpg");
    fs::write(p.media().join(odd), b"odd").unwrap();
    fs::create_dir_all(p.media().join(std::ffi::OsStr::from_bytes(b"dir-\xfe"))).unwrap();

    let full = p.full("1-full", None);

    assert_eq!(paths(&full.manifest.media.files), ["a.jpg"]);
    assert_eq!(full.manifest.skipped_names, 2);
    assert_eq!(fs::read(full.dir.join("media/a.jpg")).unwrap(), b"kept");
    let bytes = crate::backup::files::unshared_bytes(Some(&p.media()), None, None, None).unwrap();
    assert_eq!(bytes, 4);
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
pub(crate) mod run {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ashiato_build_stamp::Channel;
    use chrono::{DateTime, TimeDelta, Utc};
    use tempfile::TempDir;

    use super::{file_id, paths, put, sha, tree};
    use crate::backup::plan::{SetKind, GIB};
    use crate::backup::run::{
        read_status, run_once, scan_sets, BackupConfig, CompletedSet, DriveSpace, FailureReason,
        LastSuccess, StatusRecord,
    };
    use crate::purge_compaction::Clock;
    use crate::service::StopSignal;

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
    pub(crate) struct Site {
        root: TempDir,
        pub(crate) pool: sqlx::PgPool,
        pub(crate) now: Arc<Mutex<DateTime<Utc>>>,
        /// 差し込むドライブの大きさと空き（既定は余白を気にしない大きさ）。
        pub(crate) space: Arc<Mutex<DriveSpace>>,
        /// 選んだ置き場（選んだフォルダと印）。`None` は選んでいない。
        pub(crate) chosen: Mutex<Option<(PathBuf, String)>>,
    }

    impl Site {
        pub(crate) async fn new() -> Self {
            let site = Self {
                root: TempDir::new().unwrap(),
                pool: crate::testdb::pool().await,
                now: Arc::new(Mutex::new(
                    "2026-11-29T17:00:00Z".parse::<DateTime<Utc>>().unwrap(),
                )),
                space: Arc::new(Mutex::new(DriveSpace {
                    total: 1000 * GIB,
                    free: 900 * GIB,
                })),
                chosen: Mutex::new(None),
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

        pub(crate) fn path(&self, rel: &str) -> PathBuf {
            self.root.path().join(rel)
        }

        pub(crate) fn choose(&self, name: &str, id: &str) -> PathBuf {
            let folder = self.path("external").join(name);
            let sets = folder.join("ashiato-backups/sets");
            fs::create_dir_all(&sets).unwrap();
            fs::write(sets.join("place.json"), format!(r#"{{"id":"{id}"}}"#)).unwrap();
            *self.chosen.lock().unwrap() = Some((folder, id.to_owned()));
            sets
        }

        pub(crate) fn tool_file(&self, name: &str, body: &str) {
            fs::write(self.path("tools").join(name), body).unwrap();
        }

        pub(crate) fn calls(&self, tool: &str) -> Vec<String> {
            fs::read_to_string(self.path("tools/calls"))
                .unwrap_or_default()
                .lines()
                .filter(|l| l.starts_with(&format!("{tool} ")))
                .map(str::to_owned)
                .collect()
        }

        /// 設定のファイル（`server.json`）の中身。
        pub(crate) fn settings(&self) -> BTreeMap<String, String> {
            let url = |role: &str, pw: &str| {
                let scheme = "postgres";
                format!("{scheme}://{role}:{pw}@127.0.0.1:5999/ashiato")
            };
            let tool = |name: &str| self.path("tools").join(name).display().to_string();
            let state = |rel: &str| self.path("state").join(rel).display().to_string();
            let mut settings = BTreeMap::from(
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
            );
            if let Some((folder, id)) = self.chosen.lock().unwrap().as_ref() {
                settings.insert(
                    "ASHIATO_BACKUP_CHOSEN_DIR".to_owned(),
                    folder.display().to_string(),
                );
                settings.insert("ASHIATO_BACKUP_CHOSEN_ID".to_owned(), id.clone());
            }
            settings
        }

        pub(crate) fn config(&self) -> BackupConfig {
            self.config_from(&self.settings())
        }

        pub(crate) fn config_due_now(&self) -> BackupConfig {
            self.config().with_due_now_for_tests()
        }

        pub(crate) fn config_paused_due_now(&self) -> (BackupConfig, PathBuf) {
            let mark = self.path("pause");
            let mut settings = self.settings();
            settings.insert(
                "ASHIATO_SERVER_TEST_BACKUP_PAUSE".to_owned(),
                mark.display().to_string(),
            );
            (
                self.config_for(Channel::Official, &settings)
                    .with_due_now_for_tests(),
                mark,
            )
        }

        fn config_from(&self, settings: &BTreeMap<String, String>) -> BackupConfig {
            self.config_for(Channel::Official, settings)
        }

        pub(crate) fn config_for(
            &self,
            channel: Channel,
            settings: &BTreeMap<String, String>,
        ) -> BackupConfig {
            let mut config = BackupConfig::from_values(channel, settings).unwrap();
            let space = self.space.clone();
            config.space = Arc::new(move |_| Some(*space.lock().unwrap()));
            config.stop = &super::NEVER_STOPS;
            config
        }

        pub(crate) fn clock(&self) -> Clock {
            let now = self.now.clone();
            Arc::new(move || *now.lock().unwrap())
        }

        pub(crate) fn set_now(&self, now: DateTime<Utc>) {
            *self.now.lock().unwrap() = now;
        }

        /// 1 日進めて 1 回取る。
        pub(crate) async fn take(&self, kind: SetKind) -> Result<CompletedSet, FailureReason> {
            *self.now.lock().unwrap() += TimeDelta::days(1);
            run_once(&self.pool, &self.config(), kind, &self.clock()).await
        }

        pub(crate) async fn taken(&self, kind: SetKind) -> CompletedSet {
            self.take(kind).await.unwrap()
        }

        pub(crate) fn status(&self) -> StatusRecord {
            read_status(&self.config())
        }

        /// 置いた組の最後のものを、その置き場の最後に取れた組として状態の記録に残す
        /// （記録に無い置き場には増分を積まない。code.md R43）。
        pub(crate) fn remember(&self, sets_dir: &Path) {
            let mut record = self.status();
            let set = scan_sets(sets_dir).unwrap().sets.pop().unwrap();
            record.place_success.insert(
                set.manifest.place.clone(),
                LastSuccess {
                    name: set.name.as_str().to_owned(),
                    seq: set.manifest.seq,
                    kind: set.manifest.kind,
                    at: set.manifest.taken_at,
                    place: set.manifest.place,
                },
            );
            put(
                &self.path("state/backups"),
                "status.json",
                &serde_json::to_vec(&record).unwrap(),
            );
        }

        pub(crate) fn sets_dir(&self) -> PathBuf {
            self.path("state/backups/sets")
        }

        /// 置き場の直下の名前（並べ済み）。
        pub(crate) fn folders(&self) -> Vec<String> {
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

        /// サーバがこの `.part` を書き始めた記録（D54（仮））。
        pub(crate) fn record_writing(&self, part: &Path) {
            put(
                &self.path("state/backups"),
                "writing.json",
                &serde_json::to_vec(part).unwrap(),
            );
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
            let config = self.config_from(&settings);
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

    // code.md R59: 道具が成功で終わっても DB の写しの目録が無ければ、写せなかった回にする
    #[tokio::test]
    async fn st30_run_copy_without_its_manifest_is_a_failed_copy() {
        let site = Site::new().await;
        site.tool_file("mode", "no-manifest");

        let failed = site.take(SetKind::Full).await;

        assert_eq!(failed.unwrap_err(), FailureReason::DbCopyFailed);
        assert!(site.calls("pg_verifybackup").is_empty(), "確かめに進んだ");
        assert!(scan_sets(&site.sets_dir()).unwrap().sets.is_empty());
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
        site.record_writing(&left);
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

    // deep.md Q3・code.md R17: 製品の組み立て（`run_once`）で、変わらない原本を前の完全と共有する
    #[tokio::test]
    async fn st30_run_weekly_full_shares_unchanged_originals_with_the_previous_full() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        put(&site.path("state/archive-copies"), "c.zip", b"c");
        let first = site.taken(SetKind::Full).await;
        site.taken(SetKind::Incremental).await;
        let second = site.taken(SetKind::Full).await;

        for (rel, source) in [
            ("media/a.jpg", "state/media/a.jpg"),
            ("archive-copy/c.zip", "state/archive-copies/c.zip"),
        ] {
            let of = |set: &CompletedSet| file_id(&site.set_dir(set).join(rel));
            assert_eq!(of(&first), of(&second), "{rel} を写し直した");
            assert_ne!(of(&first), file_id(&site.path(source)), "{rel}");
        }
    }

    // code.md R21: サーバが書き始めた記録の無い残りは、ほかの利用者が置いた物かもしれないので引き継がない
    #[tokio::test]
    async fn st30_run_leftover_the_server_did_not_write_is_not_taken_over() {
        use std::os::unix::fs::PermissionsExt as _;
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        let left = site.sets_dir().join("20260101T000000Z-full.part");
        put(&left, "media/a.jpg", b"a");
        for dir in [&left, &left.join("media")] {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o777)).unwrap();
        }
        // 別の残りの記録があっても同じ
        site.record_writing(&site.sets_dir().join("20260102T000000Z-full.part"));

        let set = site.taken(SetKind::Full).await;

        let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(site.set_dir(&set)), 0o700);
        assert_eq!(mode(site.set_dir(&set).join("media")), 0o700);
        assert_eq!(site.folders(), [set.name.as_str()]);
    }

    // code.md R21: 残りの中のリンクは辿らない（先のファイルを消さず、先に写さない）
    #[tokio::test]
    async fn st30_run_leftover_links_are_never_followed() {
        for recorded in [false, true] {
            let site = Site::new().await;
            put(&site.path("state/media"), "a.jpg", b"a");
            put(&site.path("outside"), "victim.txt", b"v");
            let left = site.sets_dir().join("20260101T000000Z-full.part");
            put(&left, "archive-copy/keep.zip", b"k");
            std::os::unix::fs::symlink(site.path("outside"), left.join("media")).unwrap();
            std::os::unix::fs::symlink(site.path("outside"), left.join("archive-copy/link"))
                .unwrap();
            if recorded {
                site.record_writing(&left);
            }

            let set = site.taken(SetKind::Full).await;

            assert_eq!(tree(&site.path("outside")), ["victim.txt"]);
            assert_eq!(
                tree(&site.set_dir(&set)),
                ["db/backup_manifest", "manifest.json", "media/a.jpg"]
            );
        }
    }

    // code.md R21: 途中で落ちた回の残りは、サーバ自身の記録で引き継ぐ
    #[tokio::test]
    async fn st30_run_round_records_the_part_it_writes() {
        let site = Site::new().await;
        site.take_and_crash().await;

        let written: PathBuf =
            serde_json::from_slice(&fs::read(site.path("state/backups/writing.json")).unwrap())
                .unwrap();

        assert!(written.is_dir(), "{written:?}");
        assert!(written.to_string_lossy().ends_with(".part"));
    }

    // code.md R47: 応答の無いドライブの読み書きで止まっている間も、実行環境（ほかの口と錠を待つ仕事）を塞がない。
    // 前の組の DB の写しの目録を FIFO に替え、回がそれを読んで止まっている間に、この試験の task が動けるかを見る
    // （`#[tokio::test]` は 1 本のスレッドで走るので、回がそのスレッドで読めば、書き手を出すまで何も動かない）
    #[tokio::test]
    async fn st30_run_slow_drive_does_not_block_the_runtime() {
        use std::os::unix::fs::OpenOptionsExt as _;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Instant;

        /// Linux の `O_NONBLOCK`（読み手のいない FIFO を書きで開くと、待たずに断られる）。
        const O_NONBLOCK: i32 = 0o4000;

        let site = Site::new().await;
        let first = site.taken(SetKind::Full).await;
        let manifest = site.set_dir(&first).join("db/backup_manifest");
        let bytes = fs::read(&manifest).unwrap();
        fs::remove_file(&manifest).unwrap();
        assert!(std::process::Command::new("mkfifo")
            .arg(&manifest)
            .status()
            .unwrap()
            .success());
        // 書き終えたら、偽の道具が読めるよう普通のファイルに戻す
        let release = {
            let (manifest, bytes) = (manifest.clone(), bytes.clone());
            move |mut writer: fs::File| {
                use std::io::Write as _;
                writer.write_all(&bytes).unwrap();
                drop(writer);
                let next = manifest.with_extension("tmp");
                fs::write(&next, &bytes).unwrap();
                fs::rename(&next, &manifest).unwrap();
            }
        };
        // 塞ぐ実装でも試験が終わるよう、20 秒で別のスレッドが書き手を出す。書き手も待たずに開き、
        // さらに 20 秒のうちに読み手が来なければ諦める（回が目録を読まない形に変わっても、止まらずに落ちる。code.md R55）
        let open_writer = |manifest: &Path| {
            fs::OpenOptions::new()
                .write(true)
                .custom_flags(O_NONBLOCK)
                .open(manifest)
        };
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let rescued = Arc::new(AtomicBool::new(false));
        let watchdog = {
            let (manifest, release, rescued) = (manifest.clone(), release.clone(), rescued.clone());
            std::thread::spawn(move || {
                if wait.recv_timeout(Duration::from_secs(20)).is_ok() {
                    return;
                }
                rescued.store(true, Ordering::SeqCst);
                let deadline = Instant::now() + Duration::from_secs(20);
                while Instant::now() < deadline {
                    if let Ok(writer) = open_writer(&manifest) {
                        release(writer);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
        };
        *site.now.lock().unwrap() += TimeDelta::days(1);
        let (pool, config, clock) = (site.pool.clone(), site.config(), site.clock());
        let round =
            tokio::spawn(
                async move { run_once(&pool, &config, SetKind::Incremental, &clock).await },
            );

        // 回が目録を読みに来る（読み手が現れる）まで、この task から待つ
        let writer = loop {
            if rescued.load(Ordering::SeqCst) {
                break None;
            }
            match open_writer(&manifest) {
                Ok(writer) => break Some(writer),
                Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        };
        assert!(
            !rescued.load(Ordering::SeqCst),
            "回が目録を読む間、実行環境を塞いだ（または 20 秒のうちに目録を読みに来なかった）"
        );
        release(writer.unwrap());
        let _ = done.send(());
        watchdog.join().unwrap();

        let set = round.await.unwrap().unwrap();
        assert_eq!(set.manifest.kind, SetKind::Incremental);
    }

    // code.md R48: 断られた増分から完全へ名前を替えられなかった回も、書きかけの記録は残っている `.part` を指す
    // （次の回が引き継げ、原本を写し直さない）
    #[tokio::test]
    async fn st30_run_failed_switch_to_full_keeps_the_record_on_the_part() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        // 完全に切り替える直前の空きの確かめで、組の置き場を書けなくする（名前を替えられない。
        // 同じ名前の `.part` で塞ぐと、名前が 1 秒ずれて替えられてしまう。code.md R53）
        let sets = site.sets_dir();
        let config = switch_to_full_blocked(&site, &sets);
        *site.now.lock().unwrap() += TimeDelta::days(1);

        let result = run_once(&site.pool, &config, SetKind::Incremental, &site.clock()).await;

        set_mode(&sets, 0o700);
        assert_eq!(result.unwrap_err(), FailureReason::DbCopyFailed);
        let written: PathBuf =
            serde_json::from_slice(&fs::read(site.path("state/backups/writing.json")).unwrap())
                .unwrap();
        assert!(
            written.to_string_lossy().ends_with("-incr.part"),
            "{written:?}"
        );
        assert!(written.is_dir(), "{written:?}");
    }

    fn set_mode(dir: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// 増分を断られて完全に切り替える直前の空きの確かめ（`-incr.part` がある）で、`locked` を書けなくする組み立て。
    fn switch_to_full_blocked(site: &Site, locked: &Path) -> BackupConfig {
        site.tool_file("mode", "no-summaries");
        let mut config = site.config();
        let (sets, locked, space) = (
            site.sets_dir(),
            locked.to_path_buf(),
            *site.space.lock().unwrap(),
        );
        config.space = Arc::new(move |_: &Path| {
            let switching = fs::read_dir(&sets).unwrap().any(|entry| {
                entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with("-incr.part")
            });
            if switching {
                set_mode(&locked, 0o500);
            }
            Some(space)
        });
        config
    }

    // code.md R54: 完全へ名前を替えた後に書きかけの記録を替えられなければ、名前を戻し、記録は残っている `.part` を指す
    #[tokio::test]
    async fn st30_run_unrecorded_switch_to_full_puts_the_part_back() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        let state = site.path("state/backups");
        let config = switch_to_full_blocked(&site, &state);
        *site.now.lock().unwrap() += TimeDelta::days(1);

        let result = run_once(&site.pool, &config, SetKind::Incremental, &site.clock()).await;

        set_mode(&state, 0o700);
        assert_eq!(result.unwrap_err(), FailureReason::DbCopyFailed);
        let written: PathBuf =
            serde_json::from_slice(&fs::read(state.join("writing.json")).unwrap()).unwrap();
        assert!(
            written.to_string_lossy().ends_with("-incr.part"),
            "{written:?}"
        );
        assert!(written.is_dir(), "{written:?}");
        let full_parts = fs::read_dir(site.sets_dir())
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with("-full.part")
            })
            .count();
        assert_eq!(full_parts, 0);
    }

    // code.md R53: 消せなかった同じ秒の `.part` の名前も使わない（書きかけを用意するところで落ちない）
    #[tokio::test]
    async fn st30_run_unremovable_leftover_part_name_is_not_reused() {
        use crate::backup::plan::SetName;

        let site = Site::new().await;
        *site.now.lock().unwrap() += TimeDelta::days(1);
        let started = *site.now.lock().unwrap();
        let stuck = site.sets_dir().join(format!(
            "{}.part",
            SetName::new(started, SetKind::Full).as_str()
        ));
        put(&stuck, "locked/half", b"half");
        set_mode(&stuck.join("locked"), 0o500);

        let result = run_once(&site.pool, &site.config(), SetKind::Full, &site.clock()).await;

        set_mode(&stuck.join("locked"), 0o700);
        let set = result.unwrap();
        assert_eq!(
            set.name,
            SetName::new(started + TimeDelta::seconds(1), SetKind::Full)
        );
    }

    // code.md R49: 消せなかった残りと同じ名前は使わない（写し終えた後に名前を替えられずに落ちない）
    #[tokio::test]
    async fn st30_run_unremovable_leftover_name_is_not_reused() {
        use std::os::unix::fs::PermissionsExt as _;

        use crate::backup::plan::SetName;

        let site = Site::new().await;
        *site.now.lock().unwrap() += TimeDelta::days(1);
        let started = *site.now.lock().unwrap();
        let stuck = site
            .sets_dir()
            .join(SetName::new(started, SetKind::Full).as_str());
        put(&stuck, "locked/half", b"half");
        let lock = |mode| {
            fs::set_permissions(stuck.join("locked"), fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o500);

        let result = run_once(&site.pool, &site.config(), SetKind::Full, &site.clock()).await;

        lock(0o700);
        let set = result.unwrap();
        assert_eq!(
            set.name,
            SetName::new(started + TimeDelta::seconds(1), SetKind::Full)
        );
    }

    /// 道具が終わらない組み立て。
    fn hanging(site: &Site) -> BackupConfig {
        site.tool_file("mode", "hang");
        site.config()
    }

    // code.md R26: 終わらない道具は上限で打ち切り、失敗として残す（錠を握り続けない。完全も試さない）
    #[tokio::test]
    async fn st30_run_hung_tool_is_cut_and_recorded() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        let mut config = hanging(&site);
        config.tool_limit = Duration::from_millis(300);
        *site.now.lock().unwrap() += TimeDelta::days(1);

        let clock = site.clock();
        let round = run_once(&site.pool, &config, SetKind::Incremental, &clock);
        let result = tokio::time::timeout(Duration::from_secs(30), round)
            .await
            .expect("道具を待ち続けた");

        assert_eq!(result.unwrap_err(), FailureReason::DbCopyFailed);
        assert_eq!(
            site.status().last_failure.unwrap().reason,
            FailureReason::DbCopyFailed
        );
        assert_eq!(site.calls("pg_basebackup").len(), 2);
    }

    // code.md R23: サーバが止まる知らせで道具を打ち切り、その回は途中で落ちた回と同じ（失敗に数えない）
    #[tokio::test]
    async fn st30_run_stopping_the_server_cuts_the_running_tool() {
        let site = Site::new().await;
        let mut config = hanging(&site);
        let stop: &'static StopSignal = Box::leak(Box::default());
        config.stop = stop;
        let (pool, clock) = (site.pool.clone(), site.clock());
        let round =
            tokio::spawn(async move { run_once(&pool, &config, SetKind::Full, &clock).await });
        tokio::time::timeout(Duration::from_secs(30), async {
            while site.calls("pg_basebackup").is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("道具が始まらない");

        stop.request();

        let result = tokio::time::timeout(Duration::from_secs(30), round)
            .await
            .expect("道具を待ち続けた")
            .unwrap();
        assert!(result.is_err());
        assert_eq!(site.status(), StatusRecord::default());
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

/// 保持・時計の守り・空きの守り（Task 4）。目録のある組を日付をずらして置き場に並べ、時計とドライブを差し込む。
#[cfg(unix)]
mod keep {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;
    use std::sync::Arc;

    use chrono::{DateTime, Datelike as _, Days, NaiveDate, TimeDelta, Utc, Weekday};

    use super::run::Site;
    use super::{put, sha, tree};
    use crate::backup::files::{FileEntry, FilesManifest};
    use crate::backup::plan::SetOrigin;
    use crate::backup::plan::{
        decide, Decision, RetentionSkip, ScheduleInput, SetInfo, SetKind, SetName, GIB,
    };
    use crate::backup::run::{
        drive_containing, run_once, scan_sets, sets_in, CompletedSet, DriveSpace, FailureReason,
        SetManifest,
    };
    use ashiato_build_stamp::Channel;

    /// 日本時間の `date` の 2:00。
    fn at_two(date: NaiveDate) -> DateTime<Utc> {
        format!("{date}T02:00:00+09:00").parse().unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn before(date: NaiveDate, days: u64) -> NaiveDate {
        date.checked_sub_days(Days::new(days)).unwrap()
    }

    fn after(date: NaiveDate, days: u64) -> NaiveDate {
        date.checked_add_days(Days::new(days)).unwrap()
    }

    fn kind_on(date: NaiveDate) -> SetKind {
        if date.weekday() == Weekday::Sun {
            SetKind::Full
        } else {
            SetKind::Incremental
        }
    }

    /// 置き場に目録のある組を 1 つ置く（DB の写しは目録だけ）。
    fn lay(
        site: &Site,
        seq: u64,
        at: DateTime<Utc>,
        kind: SetKind,
        parent: Option<&str>,
        files: FilesManifest,
    ) -> String {
        let name = SetName::new(at, kind).as_str().to_owned();
        let db = br#"{"WAL-Ranges":[{"End-LSN":"0/0"}]}"#;
        let manifest = SetManifest {
            kind,
            seq,
            depends_on: parent.map(str::to_owned),
            taken_at: at,
            db_manifest_sha256: sha(db),
            place: "default".to_owned(),
            origin: SetOrigin::Scheduled,
            files,
        };
        let dir = site.sets_dir().join(&name);
        put(&dir, "db/backup_manifest", db);
        put(
            &dir,
            "manifest.json",
            &serde_json::to_vec(&manifest).unwrap(),
        );
        name
    }

    /// `from` から `until` まで毎日 2:00 の組を置く。最初と日曜は完全。返すのは古い順の名前。
    fn daily(site: &Site, from: NaiveDate, until: NaiveDate) -> Vec<(NaiveDate, String)> {
        let mut laid: Vec<(NaiveDate, String)> = Vec::new();
        let mut date = from;
        while date <= until {
            let kind = if laid.is_empty() {
                SetKind::Full
            } else {
                kind_on(date)
            };
            let parent = match kind {
                SetKind::Full => None,
                SetKind::Incremental => laid.last().map(|(_, name)| name.as_str()),
            };
            let seq = laid.len() as u64 + 1;
            let name = lay(
                site,
                seq,
                at_two(date),
                kind,
                parent,
                FilesManifest::default(),
            );
            laid.push((date, name));
            date = after(date, 1);
        }
        site.remember(&site.sets_dir());
        laid
    }

    /// `dates` に当たる組の名前。
    fn names(laid: &[(NaiveDate, String)], dates: impl Fn(NaiveDate) -> bool) -> Vec<String> {
        laid.iter()
            .filter(|(date, _)| dates(*date))
            .map(|(_, name)| name.clone())
            .collect()
    }

    async fn round_at(
        site: &Site,
        at: DateTime<Utc>,
        kind: SetKind,
    ) -> Result<CompletedSet, FailureReason> {
        *site.now.lock().unwrap() = at;
        run_once(&site.pool, &site.config(), kind, &site.clock()).await
    }

    /// `date` の 2:00 に、曜日どおりの種類の回を走らせる。
    async fn round_on(site: &Site, date: NaiveDate) -> Result<CompletedSet, FailureReason> {
        round_at(site, at_two(date), kind_on(date)).await
    }

    fn assert_present(site: &Site, expected: &[String]) {
        let folders = site.folders();
        for name in expected {
            assert!(folders.contains(name), "{name} が消えている: {folders:?}");
        }
    }

    fn assert_absent(site: &Site, expected: &[String]) {
        assert!(!expected.is_empty(), "確かめる組が無い");
        let folders = site.folders();
        for name in expected {
            assert!(!folders.contains(name), "{name} が残っている: {folders:?}");
        }
    }

    fn skipped(site: &Site) -> Option<RetentionSkip> {
        site.status().retention_skipped.map(|s| s.reason)
    }

    fn disable_local(site: &Site) {
        let config = site.config();
        let mut controls = crate::backup::controls::Controls::default();
        controls.local.enabled = false;
        crate::backup::controls::write(&config.controls_file(), &controls).unwrap();
    }

    async fn retention_only(site: &Site, at: DateTime<Utc>) {
        site.set_now(at);
        crate::backup::run::run_retention_only(&site.config(), at)
            .await
            .unwrap();
    }

    // Scenario: 拠点内を切っている間も、30 日より古い鎖は消える
    #[tokio::test]
    async fn ch45_retain_disabled_local_removes_old_chains_without_taking_a_set() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        disable_local(&site);

        retention_only(&site, at_two(today)).await;

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        assert_present(&site, &names(&laid, |d| d >= before(today, 33)));
        assert!(site.status().last_retention_only.unwrap().deleted > 0);
    }

    // Scenario: 拠点内を 60 日切っていても、最新の鎖は消えない
    #[tokio::test]
    async fn ch45_retain_disabled_local_keeps_the_latest_chain() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 60), before(today, 59));
        disable_local(&site);
        put(
            &site.path("state/backups"),
            "status.json",
            serde_json::json!({ "last_attempt": at_two(before(today, 1)) })
                .to_string()
                .as_bytes(),
        );

        retention_only(&site, at_two(today)).await;

        assert_present(&site, &names(&laid, |_| true));
    }

    // Scenario: 切っている間の保持だけの回が毎日続いても、時計が先へ進んだとはみなさない
    #[tokio::test]
    async fn ch45_retain_daily_rounds_do_not_change_the_last_skip() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 10));
        disable_local(&site);

        for offset in 0..=10 {
            retention_only(&site, at_two(after(before(today, 10), offset))).await;
        }

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        assert_eq!(site.status().retention_skipped, None);
    }

    // Scenario: 切っている間に時計が 40 日進んだ保持だけの回は、古い組を消さない
    #[tokio::test]
    async fn ch45_retain_clock_ahead_keeps_sets_and_records_reason() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 60), before(today, 59));
        disable_local(&site);
        put(
            &site.path("state/backups"),
            "status.json",
            serde_json::json!({ "last_attempt": at_two(before(today, 1)) })
                .to_string()
                .as_bytes(),
        );
        retention_only(&site, at_two(today)).await;
        let before_jump = site.folders();

        retention_only(&site, at_two(after(today, 40))).await;

        assert_eq!(site.folders(), before_jump);
        assert_eq!(skipped(&site), Some(RetentionSkip::ClockAhead));
        assert_present(&site, &names(&laid, |_| true));
    }

    #[tokio::test]
    async fn ch45_retain_disabled_chosen_place_removes_old_chains() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let chosen = site.choose("keep", "chosen-retention");
        let laid = daily(&site, before(today, 40), before(today, 1));
        for (_, name) in &laid {
            let from = site.sets_dir().join(name);
            let to = chosen.join(name);
            fs::rename(&from, &to).unwrap();
            let manifest = fs::read_to_string(to.join("manifest.json")).unwrap();
            fs::write(
                to.join("manifest.json"),
                manifest.replace("\"place\":\"default\"", "\"place\":\"chosen-retention\""),
            )
            .unwrap();
        }
        disable_local(&site);

        retention_only(&site, at_two(today)).await;

        for name in names(&laid, |d| d < before(today, 33)) {
            assert!(!chosen.join(&name).exists(), "{name} が残っている");
        }
        for name in names(&laid, |d| d >= before(today, 33)) {
            assert!(chosen.join(&name).is_dir(), "{name} が消えている");
        }
    }

    // Scenario: 保持だけの回は、取れていないの数え始めにならない
    #[tokio::test]
    async fn ch45_retain_rounds_do_not_start_failure_counters() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        daily(&site, before(today, 40), before(today, 1));
        disable_local(&site);

        for offset in 0..3 {
            retention_only(&site, at_two(after(today, offset))).await;
        }

        let status = site.status();
        assert_eq!(status.first_attempt, None);
        assert_eq!(status.failing_since, None);
    }

    /// 空きが全く無いドライブにする。
    fn fill_drive(site: &Site) {
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 0,
        };
    }

    // Scenario: 30 日前の日を含む鎖は丸ごと残る
    #[tokio::test]
    async fn st30_keep_chain_holding_the_thirtieth_day_stays_whole() {
        let site = Site::new().await;
        let today = day("2026-12-05"); // 土曜。34 日前は日曜
        let first_full = before(today, 34);
        let laid = daily(&site, before(today, 48), before(today, 1));

        round_on(&site, today).await.unwrap();

        assert_present(&site, &names(&laid, |d| d >= first_full));
        assert_absent(&site, &names(&laid, |d| d < first_full));
        assert_eq!(skipped(&site), None);
    }

    // Scenario: 30 日より古い鎖は消える
    #[tokio::test]
    async fn st30_keep_chain_older_than_thirty_days_is_removed() {
        let site = Site::new().await;
        let today = day("2026-12-04"); // 金曜。40 日前と 33 日前は日曜
        let laid = daily(&site, before(today, 40), before(today, 1));

        round_on(&site, today).await.unwrap();

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        assert_present(&site, &names(&laid, |d| d >= before(today, 33)));
    }

    // Scenario: 長く止まっていても、最新の 1 組は消えない
    #[tokio::test]
    async fn st30_keep_latest_chain_survives_a_long_stop() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        // 木曜の完全と、金曜・土曜の増分（鎖は 1 つ）
        let laid = daily(&site, before(today, 50), before(today, 48));
        // 昨日も取りにいった（時計の守りで見送ると、最新の鎖を残す規則まで届かない。code.md R38）
        let record = serde_json::json!({ "last_attempt": at_two(before(today, 1)) });
        put(
            &site.path("state/backups"),
            "status.json",
            record.to_string().as_bytes(),
        );
        fill_drive(&site);

        assert_eq!(
            round_on(&site, today).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_eq!(skipped(&site), None);
        assert_eq!(
            site.status().last_attempt,
            Some(at_two(today)),
            "保持の段まで進んでいない"
        );
        assert_present(&site, &names(&laid, |_| true));
    }

    // Scenario: 空きが足りずに取れなかった回も、30 日より古い鎖を消す
    #[tokio::test]
    async fn st30_keep_round_without_space_still_removes_old_chains() {
        let site = Site::new().await;
        let today = day("2026-12-04"); // 金曜。40・33・26・19・12・5 日前が日曜
        let laid = daily(&site, before(today, 40), before(today, 1));
        fill_drive(&site);

        assert_eq!(
            round_on(&site, today).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        assert_eq!(site.folders(), names(&laid, |d| d >= before(today, 33)));
    }

    // Scenario: 空きが足りなくても、30 日以内の組は消さない
    #[tokio::test]
    async fn st30_keep_round_without_space_keeps_sets_within_thirty_days() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 26), before(today, 1));
        fill_drive(&site);

        assert_eq!(
            round_on(&site, today).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_eq!(site.folders(), names(&laid, |_| true));
    }

    // Scenario: 移行の前の退避は保持で消えない
    #[tokio::test]
    async fn st30_keep_dumps_taken_before_migrations_stay() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        let backups = site.sets_dir().parent().unwrap().to_owned();
        let old = SetName::new(at_two(before(today, 60)), SetKind::Full);
        let dumps = [
            format!("pre-migrate/{}.dump", old.as_str()),
            format!("pre-migrate/{}/manifest.json", old.as_str()),
        ];
        for dump in &dumps {
            put(&backups, dump, b"dump");
        }

        round_on(&site, today).await.unwrap();

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        for dump in &dumps {
            assert!(backups.join(dump).is_file(), "{dump} が消えている");
        }
    }

    // Scenario: 時計が 40 日進んでも古い組は消えない
    #[tokio::test]
    async fn st30_keep_clock_forty_days_ahead_removes_nothing() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));

        round_on(&site, after(today, 40)).await.unwrap();

        assert_present(&site, &names(&laid, |_| true));
    }

    // Scenario: 消さなかった回は、状態に理由が出る
    #[tokio::test]
    async fn st30_keep_skipped_round_records_its_reason() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        daily(&site, before(today, 40), before(today, 1));
        let jumped = after(today, 40);

        round_on(&site, jumped).await.unwrap();

        let skip = site.status().retention_skipped.unwrap();
        assert_eq!(skip.reason, RetentionSkip::ClockAhead);
        assert_eq!(skip.at, at_two(jumped));
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(site.config().status_file()).unwrap()).unwrap();
        assert_eq!(json["retention_skipped"]["reason"], "clock_ahead");
        // 次の回が消せても、最後に消さなかった回は残る
        round_on(&site, after(jumped, 1)).await.unwrap();
        assert_eq!(site.status().retention_skipped, Some(skip));
    }

    // Scenario: 前回から 2 日ちょうど先なら消し、2 日と 1 分先なら消さない
    #[tokio::test]
    async fn st30_keep_two_days_ahead_is_the_boundary() {
        let last = day("2026-12-02");
        let two_days = at_two(last) + TimeDelta::days(2);
        for (at, removes) in [(two_days, true), (two_days + TimeDelta::minutes(1), false)] {
            let site = Site::new().await;
            let laid = daily(&site, before(last, 40), last);
            let old = names(&laid, |d| d < before(last, 33));

            round_at(&site, at, SetKind::Incremental).await.unwrap();

            if removes {
                assert_absent(&site, &old);
                assert_eq!(skipped(&site), None);
            } else {
                assert_present(&site, &old);
                assert_eq!(skipped(&site), Some(RetentionSkip::ClockAhead));
            }
        }
    }

    // Scenario: 時計が戻った後に取った組は、時計が直っても消えない
    #[tokio::test]
    async fn st30_keep_set_taken_under_a_rewound_clock_stays_after_recovery() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));

        let rewound = round_at(&site, at_two(before(today, 35)), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(skipped(&site), Some(RetentionSkip::ClockBehind));
        assert_present(&site, &names(&laid, |_| true));
        // 直った日は前回から 35 日先なので、時計が先へ進んだ回でもある。次の日も前の組は消さない
        round_on(&site, today).await.unwrap();
        round_on(&site, after(today, 1)).await.unwrap();
        assert_present(&site, &names(&laid, |_| true));
        assert_present(&site, &[rewound.name.as_str().to_owned()]);
    }

    // Scenario: 時計が直ってから 31 日経てば、時計が戻っていた間の組も消える
    #[tokio::test]
    async fn st30_keep_rewound_set_is_removed_thirty_one_days_after_recovery() {
        let site = Site::new().await;
        let recovered = day("2026-12-06"); // 日曜。直った回は完全で、前の鎖はそこで閉じる
        let laid = daily(&site, before(recovered, 14), before(recovered, 1));
        let rewound = round_at(&site, at_two(before(recovered, 35)), SetKind::Incremental)
            .await
            .unwrap();
        assert_eq!(
            rewound.manifest.depends_on.as_deref(),
            Some(laid.last().unwrap().1.as_str())
        );
        let rewound = vec![rewound.name.as_str().to_owned()];

        for offset in 0..30 {
            round_on(&site, after(recovered, offset)).await.unwrap();
        }
        // 30 日目までは、前の正しい組の日付が下限の日なので残る
        assert_present(&site, &rewound);

        round_on(&site, after(recovered, 30)).await.unwrap();

        assert_absent(&site, &rewound);
        assert_absent(&site, &names(&laid, |d| d >= before(recovered, 7)));
    }

    // Scenario: 時計が正しければ古い組は消える
    #[tokio::test]
    async fn st30_keep_correct_clock_removes_old_chains() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 47), before(today, 1));

        round_on(&site, today).await.unwrap();

        assert_absent(&site, &names(&laid, |d| d < before(today, 33)));
        assert_eq!(skipped(&site), None);
    }

    // 状態の記録が無くなっても、置き場の 1 つ前の組と時刻を比べて守る
    #[tokio::test]
    async fn st30_keep_lost_status_record_still_guards_the_clock() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        fs::remove_file(site.config().status_file()).unwrap();

        round_on(&site, after(today, 40)).await.unwrap();

        assert_present(&site, &names(&laid, |_| true));
        assert_eq!(skipped(&site), Some(RetentionSkip::ClockAhead));
    }

    // 空き以外で失敗した回は保持を走らせない
    #[tokio::test]
    async fn st30_keep_round_failed_for_another_reason_removes_nothing() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        site.tool_file("mode", "copy-fail");

        assert_eq!(
            round_on(&site, today).await.unwrap_err(),
            FailureReason::DbCopyFailed
        );

        assert_present(&site, &names(&laid, |_| true));
    }

    // 消せない組があれば、それが依る古い組は消さずに止まる
    #[tokio::test]
    async fn st30_keep_stops_at_a_set_that_cannot_be_removed() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        let old = names(&laid, |d| d < before(today, 33));
        // 新しい方から消すので、2 番目に新しい組を消せなくする
        let stuck = site.sets_dir().join(&old[old.len() - 2]);
        fs::set_permissions(&stuck, fs::Permissions::from_mode(0o500)).unwrap();

        let result = round_on(&site, today).await;

        fs::set_permissions(&stuck, fs::Permissions::from_mode(0o700)).unwrap();
        result.unwrap();
        assert_absent(&site, &old[old.len() - 1..]);
        assert_present(&site, &old[..old.len() - 1]);
        let readable = scan_sets(&site.sets_dir()).unwrap();
        assert!(readable
            .sets
            .iter()
            .any(|s| s.name.as_str() == old[old.len() - 2]));
    }

    // 残す組が目録の読めない組に依るときは、鎖が分からないので消さない
    #[tokio::test]
    async fn st30_keep_unreadable_set_in_a_kept_chain_removes_nothing() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let laid = daily(&site, before(today, 40), before(today, 1));
        let broken = &names(&laid, |d| d == before(today, 31))[0];
        fs::write(site.sets_dir().join(broken).join("manifest.json"), b"{").unwrap();

        round_on(&site, today).await.unwrap();

        assert_present(&site, &names(&laid, |_| true));
    }

    /// 前の増分の大きさが分かる置き場を作り、次の増分の見込み（その 2 倍）を返す。
    fn lay_previous_incremental(site: &Site, today: NaiveDate) -> u64 {
        let laid = daily(site, before(today, 2), before(today, 1));
        let dir = site.sets_dir().join(&laid[1].1);
        put(&dir, "db/base.tar", &vec![0; 100_000]);
        let bytes: u64 = tree(&dir)
            .iter()
            .map(|rel| fs::metadata(dir.join(rel)).unwrap().len())
            .sum();
        bytes * 2
    }

    /// 大きさ `total` のドライブで、見込みを足した後の空きが `left` になるようにして 1 回走らせる。
    async fn round_leaving(total: u64, left: u64) -> (Site, Result<CompletedSet, FailureReason>) {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let estimate = lay_previous_incremental(&site, today);
        *site.space.lock().unwrap() = DriveSpace {
            total,
            free: estimate + left,
        };
        let result = round_on(&site, today).await;
        (site, result)
    }

    fn assert_refused(site: &Site, result: Result<CompletedSet, FailureReason>) {
        assert_eq!(result.unwrap_err(), FailureReason::NoSpace);
        assert_eq!(site.folders().len(), 2, "組か書きかけができている");
        assert!(site.calls("pg_basebackup").is_empty());
        assert_eq!(
            site.status().last_failure.unwrap().reason,
            FailureReason::NoSpace
        );
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(site.config().status_file()).unwrap()).unwrap();
        assert_eq!(json["last_failure"]["reason"], "no_space");
        assert!(!site.status().full_required);
    }

    // Scenario: 余白が残らない回は取らずに失敗として残す
    #[tokio::test]
    async fn st30_keep_round_without_margin_is_recorded_as_no_space() {
        // 見込みは入るが、余白（20 GB）が残らない
        let (site, result) = round_leaving(100 * GIB, 20 * GIB - 1).await;

        assert_refused(&site, result);
    }

    // Scenario: 小さいドライブでは 20 GB の余白が効く
    #[tokio::test]
    async fn st30_keep_small_drive_needs_twenty_gigabytes() {
        let (site, result) = round_leaving(100 * GIB, 19 * GIB).await;

        assert_refused(&site, result);
    }

    // Scenario: 大きいドライブでも余白は 20 GB
    #[tokio::test]
    async fn st30_keep_large_drive_still_needs_only_twenty_gigabytes() {
        let (site, result) = round_leaving(931 * GIB, 25 * GIB).await;

        let set = result.unwrap();
        assert_eq!(set.manifest.kind, SetKind::Incremental);
        assert!(site.sets_dir().join(set.name.as_str()).is_dir());
    }

    // Scenario: 余白が残る回は取る
    #[tokio::test]
    async fn st30_keep_round_with_margin_is_taken() {
        let (site, result) = round_leaving(100 * GIB, 21 * GIB).await;

        let set = result.unwrap();
        assert_eq!(set.manifest.kind, SetKind::Incremental);
        assert!(site.sets_dir().join(set.name.as_str()).is_dir());
    }

    // 増分を断られて完全に替える回は、完全の見込みで空きを確かめ直す
    #[tokio::test]
    async fn st30_keep_fallback_to_full_checks_the_room_again() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let estimate = lay_previous_incremental(&site, today);
        // 増分の見込みは入るが、DB の大きさは入らない
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 20 * GIB + estimate,
        };
        site.tool_file("mode", "no-summaries");

        let result = round_on(&site, today).await;

        assert_eq!(result.unwrap_err(), FailureReason::NoSpace);
        assert_eq!(site.folders().len(), 2, "書きかけが残っている");
        assert_eq!(site.calls("pg_basebackup").len(), 1);
    }

    // 完全の見込みは、DB の大きさと、前の完全と共有できない原本の和
    #[tokio::test]
    async fn st30_keep_full_estimate_counts_only_unshared_originals() {
        const ORIGINAL: u64 = 64 * 1024 * 1024;
        let site = Site::new().await;
        let media = site.config().media_dir.unwrap();
        fs::File::create(media.join("big.bin"))
            .unwrap()
            .set_len(ORIGINAL)
            .unwrap();
        let database: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
            .fetch_one(&site.pool)
            .await
            .unwrap();
        // DB は入るが、原本の全部は入らない空き
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 20 * GIB + u64::try_from(database).unwrap() + ORIGINAL / 2,
        };
        let today = day("2026-12-06");

        assert_eq!(
            round_on(&site, today).await.unwrap_err(),
            FailureReason::NoSpace
        );

        // 前の完全の組に同じ原本があれば、見込みに数えない
        let mut files = FilesManifest::default();
        files.media.files.push(FileEntry {
            path: "big.bin".into(),
            size: ORIGINAL,
            sha256: String::new(),
        });
        lay(
            &site,
            1,
            at_two(before(today, 7)),
            SetKind::Full,
            None,
            files,
        );
        round_on(&site, today).await.unwrap();
    }

    // 途中で止まった回の写し終えた原本は、続きの回の見込みに数えず、残りは空きを確かめる前に片付ける
    #[tokio::test]
    async fn st30_keep_interrupted_round_does_not_count_copied_originals() {
        const ORIGINAL: u64 = 64 * 1024 * 1024;
        let site = Site::new().await;
        let media = site.config().media_dir.unwrap();
        let left = site.sets_dir().join("20260101T000000Z-full.part");
        for path in [media.join("big.bin"), left.join("media/big.bin")] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::File::create(path).unwrap().set_len(ORIGINAL).unwrap();
        }
        site.record_writing(&left);
        let useless = site.sets_dir().join("20260102T000000Z-full.part");
        put(&useless, "db/half", b"half");
        let database: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
            .fetch_one(&site.pool)
            .await
            .unwrap();
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 20 * GIB + u64::try_from(database).unwrap() + ORIGINAL / 2,
        };

        let set = round_on(&site, day("2026-12-06")).await.unwrap();

        assert_eq!(site.folders(), [set.name.as_str()]);
    }

    // 空きが足りない回も、引き継ぐ残りは原本だけを残す（書きかけの DB が空きを塞いだままにしない）
    #[tokio::test]
    async fn st30_keep_refused_round_keeps_only_the_originals_of_a_leftover() {
        let site = Site::new().await;
        let left = site.sets_dir().join("20260101T000000Z-full.part");
        put(&left, "media/a.jpg", b"a");
        put(&left, "db/half", b"half");
        site.record_writing(&left);
        fill_drive(&site);

        assert_eq!(
            round_on(&site, day("2026-12-06")).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_eq!(tree(&left), ["media/a.jpg"]);
    }

    // ドライブを測れない回は取らない
    #[tokio::test]
    async fn st30_keep_unmeasurable_drive_is_not_written() {
        let site = Site::new().await;
        let mut config = site.config();
        config.space = Arc::new(|_| None);

        let result = run_once(&site.pool, &config, SetKind::Full, &site.clock()).await;

        assert_eq!(result.unwrap_err(), FailureReason::NoSpace);
        assert!(site.folders().is_empty());
    }

    #[test]
    fn st30_keep_drive_is_the_deepest_mount_holding_the_place() {
        let space = |total| DriveSpace { total, free: 1 };
        let drives = [
            (Path::new("/").into(), space(1)),
            (Path::new("/mnt/backup").into(), space(2)),
            (Path::new("/mnt/back").into(), space(3)),
        ];
        let pick = |path: &str| drive_containing(Path::new(path), drives.clone());
        assert_eq!(pick("/mnt/backup/sets"), Some(space(2)));
        assert_eq!(pick("/var/lib/sets"), Some(space(1)));
        assert_eq!(
            drive_containing(Path::new("/var/lib"), drives[1..].to_vec()),
            None
        );
    }

    #[tokio::test]
    async fn st30_keep_real_drive_of_the_place_is_measured() {
        let site = Site::new().await;
        let config = crate::backup::run::BackupConfig::from_values(
            ashiato_build_stamp::Channel::Official,
            &std::collections::BTreeMap::from([
                ("DATABASE_URL".to_owned(), {
                    let scheme = "postgres";
                    format!("{scheme}://a@127.0.0.1:5432/ashiato")
                }),
                (
                    "ASHIATO_STATE_DIR".to_owned(),
                    site.path("state").display().to_string(),
                ),
            ]),
        )
        .unwrap();

        let space = (config.space)(&site.path("state")).unwrap();

        assert!(space.total > 0 && space.free <= space.total);
    }

    // ---- 時計が先へ進んだ回の後に残す組（Task 13。Q11・Q12・D50・D52） ----

    /// 毎日取れていて 30 日の保持が当たっている置き場。`today` の回まで取り、残っている組の名前を返す。
    async fn established(site: &Site, today: NaiveDate) -> Vec<String> {
        // 30 日前の日を含む鎖が日曜の完全から始まるように並べる
        let thirtieth = before(today, 30);
        let sunday = before(
            thirtieth,
            u64::from(thirtieth.weekday().num_days_from_sunday()),
        );
        daily(site, sunday, before(today, 1));
        round_on(site, today).await.unwrap();
        let sets = site.folders();
        assert!(sets.len() > 30, "{sets:?}");
        assert_eq!(skipped(site), None);
        sets
    }

    /// `from` から `until` まで毎日 1 回ずつ取る。
    async fn daily_rounds(site: &Site, from: NaiveDate, until: NaiveDate) {
        let mut date = from;
        while date <= until {
            round_on(site, date).await.unwrap();
            date = after(date, 1);
        }
    }

    /// DB の写しが失敗する回。
    async fn failed_round_on(site: &Site, date: NaiveDate) {
        site.tool_file("mode", "copy-fail");
        assert_eq!(
            round_on(site, date).await.unwrap_err(),
            FailureReason::DbCopyFailed
        );
        site.tool_file("mode", "ok");
    }

    fn skipped_at(site: &Site) -> Option<(DateTime<Utc>, RetentionSkip)> {
        site.status().retention_skipped.map(|s| (s.at, s.reason))
    }

    // Scenario: 時計が 40 日進んだまま次の日の組が取れても、進む前の組は残る
    #[tokio::test]
    async fn st30_ahead_next_day_under_the_jumped_clock_keeps_the_earlier_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);

        daily_rounds(&site, jumped, after(jumped, 1)).await;

        assert_present(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだ回から 29 日後の組が取れても、進む前の組は残る
    #[tokio::test]
    async fn st30_ahead_twenty_nine_days_after_the_jump_keeps_the_earlier_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);

        daily_rounds(&site, jumped, after(jumped, 29)).await;

        assert_present(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだ回から 30 日後の組が取れると、進む前の鎖は消える
    #[tokio::test]
    async fn st30_ahead_thirty_days_after_the_jump_removes_the_earlier_chains() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);
        round_at(&site, at_two(jumped), SetKind::Full)
            .await
            .unwrap();

        daily_rounds(&site, after(jumped, 1), after(jumped, 30)).await;

        assert_absent(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだ回が失敗しても、次の日の回は進む前の組を消さない
    #[tokio::test]
    async fn st30_ahead_failed_jump_round_still_guards_the_next_day() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);
        failed_round_on(&site, jumped).await;

        round_on(&site, after(jumped, 1)).await.unwrap();

        assert_present(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだ回が失敗しても、消さなかった理由は clock_ahead で残る
    #[tokio::test]
    async fn st30_ahead_failed_jump_round_records_clock_ahead() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        established(&site, today).await;
        let jumped = after(today, 40);

        failed_round_on(&site, jumped).await;

        assert_eq!(
            skipped_at(&site),
            Some((at_two(jumped), RetentionSkip::ClockAhead))
        );
    }

    // Scenario: 進む前の組を残している間の回は、消さなかった回に数えない
    #[tokio::test]
    async fn st30_ahead_rounds_that_only_keep_the_earlier_sets_are_not_skips() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);

        daily_rounds(&site, jumped, after(jumped, 1)).await;

        assert_present(&site, &earlier);
        assert_eq!(
            skipped_at(&site),
            Some((at_two(jumped), RetentionSkip::ClockAhead))
        );
    }

    // Scenario: 時計が直った後も、進む前の組は直った回から 29 日後まで残る
    #[tokio::test]
    async fn st30_ahead_recovered_clock_keeps_the_earlier_sets_for_twenty_nine_days() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        round_on(&site, after(today, 40)).await.unwrap();
        let recovered = after(today, 1);

        daily_rounds(&site, recovered, after(recovered, 29)).await;

        assert_present(&site, &earlier);
    }

    // Scenario: 時計が直った回から 30 日後の組が取れると、進む前の鎖は消える
    #[tokio::test]
    async fn st30_ahead_recovered_clock_removes_the_earlier_chains_after_thirty_days() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        round_at(&site, at_two(after(today, 40)), SetKind::Full)
            .await
            .unwrap();
        let recovered = after(today, 1);

        daily_rounds(&site, recovered, after(recovered, 30)).await;

        assert_absent(&site, &earlier);
    }

    // Scenario: 3 日止めた PC を起こした次の日も、止める前の組は残る
    #[tokio::test]
    async fn st30_ahead_three_days_off_keeps_the_earlier_sets_the_next_day() {
        let site = Site::new().await;
        let friday = day("2026-12-04");
        let earlier = established(&site, friday).await;
        let monday = after(friday, 3);
        round_at(&site, at_two(monday), SetKind::Full)
            .await
            .unwrap();

        round_on(&site, after(monday, 1)).await.unwrap();

        assert_present(&site, &earlier);
    }

    // Scenario: 毎週 3 日止める使い方でも、90 日より前の組は残らない
    #[tokio::test]
    async fn st30_ahead_weekly_three_days_off_leaves_nothing_older_than_ninety_days() {
        let site = Site::new().await;
        let first_monday = day("2026-12-07");
        for week in 0..20 {
            let monday = after(first_monday, week * 7);
            // 日曜は止まっていたので、月曜は完全
            round_at(&site, at_two(monday), SetKind::Full)
                .await
                .unwrap();
            daily_rounds(&site, after(monday, 1), after(monday, 4)).await;
        }

        let last_friday = after(first_monday, 19 * 7 + 4);
        let limit = at_two(before(last_friday, 90));
        let sets = scan_sets(&site.sets_dir()).unwrap().sets;
        assert!(sets.len() >= 25, "{}", sets.len());
        for set in sets {
            assert!(set.manifest.taken_at >= limit, "{:?}", set.name);
        }
    }

    // Scenario: 時計が戻った回が失敗した次の日に、戻ったまま取れた回の理由は order_mismatch になる
    #[tokio::test]
    async fn st30_ahead_failed_rewound_round_leaves_the_next_to_the_order_check() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        established(&site, before(today, 1)).await;
        failed_round_on(&site, before(today, 5)).await;

        round_on(&site, before(today, 4)).await.unwrap();

        assert_eq!(
            skipped_at(&site),
            Some((at_two(before(today, 4)), RetentionSkip::OrderMismatch))
        );
    }

    // Scenario: PC を止めた後の 30 日のうちに時計が 1 回だけ進んで直っても、止める前の組は残る
    #[tokio::test]
    async fn st30_ahead_one_jump_after_a_stop_keeps_the_sets_from_before_the_stop() {
        let site = Site::new().await;
        let saturday = day("2026-12-05");
        let earlier = established(&site, saturday).await;
        let woken = after(saturday, 5);
        round_at(&site, at_two(woken), SetKind::Full).await.unwrap();
        round_on(&site, after(woken, 1)).await.unwrap();
        round_on(&site, after(woken, 2 + 40)).await.unwrap();

        daily_rounds(&site, after(woken, 3), after(woken, 4)).await;

        assert_present(&site, &earlier);
    }

    /// 時計が 40 日先へ進んだ完全の回の後、続く 10 回の増分の回で、前回から 3 日ずつ先へ進める（code.md R56）。
    /// 戻りは、最後に飛んだ回の日と、最初の回の後に飛んだ回の数（毎日の回は呼び出し側が回す）。
    async fn ten_jumps(site: &Site, today: NaiveDate) -> (NaiveDate, u64) {
        const JUMPS: u64 = 10;
        let jumped = after(today, 40);
        round_at(site, at_two(jumped), SetKind::Full).await.unwrap();
        let mut date = jumped;
        for _ in 0..JUMPS {
            date = after(date, 3);
            round_at(site, at_two(date), SetKind::Incremental)
                .await
                .unwrap();
        }
        (date, JUMPS)
    }

    // Scenario: 時計が先へ進んだ後に 10 日続けて飛んでも、進む前の組は 29 日後まで残る
    #[tokio::test]
    async fn st30_ahead_ten_jumps_in_a_row_keep_the_earlier_sets_until_the_twenty_ninth_round() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let (last_jump, rounds) = ten_jumps(&site, today).await;

        // 29 回目の回まで、毎日の回を取る（飛んだ回の保持は走らない）
        daily_rounds(&site, after(last_jump, 1), after(last_jump, 29 - rounds)).await;

        assert_present(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだ後に 10 日続けて飛んでも、30 回目の回で進む前の鎖は消える
    #[tokio::test]
    async fn st30_ahead_ten_jumps_in_a_row_remove_the_earlier_chains_at_the_thirtieth_round() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let (last_jump, rounds) = ten_jumps(&site, today).await;

        daily_rounds(&site, after(last_jump, 1), after(last_jump, 30 - rounds)).await;

        assert_absent(&site, &earlier);
    }

    // Scenario: 時計が先へ進んだまま、もう一度 40 日進んでも、最初に進む前の組は残る
    #[tokio::test]
    async fn st30_ahead_second_jump_keeps_the_sets_from_before_the_first() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let first = after(today, 40);
        daily_rounds(&site, first, after(first, 10)).await;
        let second = after(first, 10 + 40);
        round_on(&site, second).await.unwrap();

        round_on(&site, after(second, 1)).await.unwrap();

        assert_present(&site, &earlier);
    }

    // Scenario: 状態の記録を失っても、時計が先へ進んだ回より前の組は残る
    #[tokio::test]
    async fn st30_ahead_lost_status_record_is_recounted_from_the_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        let jumped = after(today, 40);
        round_on(&site, jumped).await.unwrap();
        fs::remove_file(site.config().status_file()).unwrap();

        daily_rounds(&site, after(jumped, 1), after(jumped, 2)).await;

        assert_present(&site, &earlier);
        // 数え直した結果は記録に書く
        let recounted = site.status().clock_jumps;
        assert_eq!(recounted.len(), 1, "{recounted:?}");
        assert_eq!(recounted[0].at, at_two(jumped));
        assert_eq!(recounted[0].previous, at_two(today));
    }

    // Scenario: 空きが足りない日が 3 日続いても、30 日より古い鎖は消える
    #[tokio::test]
    async fn st30_ahead_three_days_without_space_still_remove_old_chains() {
        let site = Site::new().await;
        let friday = day("2026-12-04");
        // 最も古い鎖は 11/1（日）から 11/7（土）まで。4 日後の下限 11/8 で期間を過ぎる
        let laid = daily(&site, day("2026-11-01"), before(friday, 1));
        round_on(&site, friday).await.unwrap();
        let oldest = names(&laid, |d| d <= day("2026-11-07"));
        fill_drive(&site);
        for offset in 1..=3 {
            assert_eq!(
                round_on(&site, after(friday, offset)).await.unwrap_err(),
                FailureReason::NoSpace
            );
        }
        assert_present(&site, &oldest);

        assert_eq!(
            round_on(&site, after(friday, 4)).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_absent(&site, &oldest);
    }

    // Scenario: 時計が先へ進んだ回は、空きが足りなくても古い組を消さない
    #[tokio::test]
    async fn st30_ahead_jump_round_without_space_removes_nothing() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;
        fill_drive(&site);

        assert_eq!(
            round_on(&site, after(today, 40)).await.unwrap_err(),
            FailureReason::NoSpace
        );

        assert_present(&site, &earlier);
        assert_eq!(skipped(&site), Some(RetentionSkip::ClockAhead));
    }

    // 進んだ回の失敗が記録に残ったまま時計が直っても、戻りと見るのは直った最初の回だけ
    #[tokio::test]
    async fn st30_ahead_recovery_after_a_failed_jump_is_behind_only_once() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        established(&site, today).await;
        failed_round_on(&site, after(today, 40)).await;
        let recovered = after(today, 1);

        daily_rounds(&site, recovered, after(recovered, 2)).await;

        assert_eq!(
            skipped_at(&site),
            Some((at_two(recovered), RetentionSkip::ClockBehind))
        );
        assert_eq!(
            site.status().last_attempt,
            Some(at_two(after(recovered, 2)))
        );
    }

    // 本番の判定が決めた種類で取っても、進む前の組は残る（review/code.md R1）
    #[tokio::test]
    async fn st30_ahead_kinds_chosen_by_the_schedule_keep_the_earlier_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let earlier = established(&site, today).await;

        for date in [after(today, 40), after(today, 41)] {
            let now = at_two(date);
            let sets: Vec<SetInfo> = sets_in(&site.config().default_place())
                .iter()
                .map(CompletedSet::info)
                .collect();
            let decision = decide(&ScheduleInput {
                now,
                channel: Channel::Official,
                sets: &sets,
                other_taken: &[],
                booted_at: now - TimeDelta::days(1),
                running: false,
                updating: false,
                rewriting: false,
                failures: &[],
            });
            let Decision::Take(kind) = decision else {
                panic!("取らない判定になった: {decision:?}");
            };
            round_at(&site, now, kind).await.unwrap();
        }

        assert_present(&site, &earlier);
    }
}

/// 予定の仕事（Task 5）。本物の見直しの繰り返し（`backup::watch`）を起こし、`tokio` の時計を 60 秒ずつ進めて、
/// 差し込んだ壁時計を 1 分ずつ動かす。道具は偽物、DB はテスト用。
#[cfg(unix)]
pub(crate) mod sched {
    use std::collections::BTreeMap;
    use std::fs;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use ashiato_build_stamp::Channel;
    use chrono::{DateTime, TimeDelta, Utc};
    use tokio::sync::watch;

    use super::put;
    use super::run::Site;
    use crate::backup::plan::{SetKind, GIB};
    use crate::backup::run::{
        read_status, run_once, scan_sets, BackupConfig, CompletedSet, DriveSpace, FailureReason,
    };
    use crate::purge_compaction::{self, MaintenanceLock, POLL};
    use crate::purge_compaction_tests::{erase_body, filenodes, settle};

    /// 日本時間の時刻。2026-11-29 は日曜、11-30 は月曜。
    pub(crate) fn jst(text: &str) -> DateTime<Utc> {
        format!("{text}+09:00").parse().unwrap()
    }

    /// 本当の時間で少し待つ（`tokio` の時計は止めたまま）。
    async fn real_sleep() {
        tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(5)))
            .await
            .unwrap();
    }

    async fn real_wait(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "{what} が来ない"
            );
            real_sleep().await;
        }
    }

    /// `tokio` の時計を止め、`advance` だけで進むようにする。返した値を持つ間は、DB や道具を待っていても
    /// 時計が勝手に飛ばない（走っている別スレッドの仕事がある間、`tokio` は時計を自動で進めない）。
    pub(crate) fn freeze() -> mpsc::Sender<()> {
        tokio::time::pause();
        let (hold, released) = mpsc::channel::<()>();
        drop(tokio::task::spawn_blocking(move || released.recv()));
        hold
    }

    /// 長さ `wait` の待ちが 1 回明けるだけ時計を進める（`tokio` の待ちは次のミリ秒に切り上がる）。
    async fn pass(wait: Duration) {
        tokio::time::advance(wait + Duration::from_millis(1)).await;
    }

    /// 起きているサーバの予定の仕事。落とすと止まる。
    pub(crate) struct Server<'a> {
        site: &'a Site,
        reviews: watch::Receiver<u64>,
        task: tokio::task::JoinHandle<()>,
    }

    impl Drop for Server<'_> {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    impl<'a> Server<'a> {
        /// 壁時計を `at` にして起こす（最初の見直しは待たない）。
        fn spawn_at(site: &'a Site, at: &str, config: BackupConfig, lock: MaintenanceLock) -> Self {
            *site.now.lock().unwrap() = jst(at);
            let (count, reviews) = watch::channel(0_u64);
            let task = tokio::spawn(crate::backup::watch(
                site.pool.clone(),
                config,
                lock,
                site.clock(),
                move || count.send_modify(|n| *n += 1),
            ));
            Self {
                site,
                reviews,
                task,
            }
        }

        /// 起こして、最初の見直しが終わるまで待つ。
        pub(crate) async fn boot(site: &'a Site, at: &str) -> Server<'a> {
            Self::boot_with(site, at, site.config(), MaintenanceLock::default()).await
        }

        pub(crate) async fn boot_with(
            site: &'a Site,
            at: &str,
            config: BackupConfig,
            lock: MaintenanceLock,
        ) -> Server<'a> {
            let mut server = Self::spawn_at(site, at, config, lock);
            server.reviewed().await;
            server
        }

        async fn reviewed(&mut self) {
            let reviews = &self.reviews;
            real_wait("見直し", || reviews.has_changed().unwrap()).await;
            self.reviews.mark_unchanged();
        }

        /// 壁時計を `at` にして、`tokio` の時計を見直し 1 回分進める。
        pub(crate) async fn tick(&mut self, at: DateTime<Utc>) {
            self.tick_after(at, POLL).await;
        }

        /// 壁時計を `at` にして、`tokio` の時計を `wait` だけ進め、次の見直しを待つ（`wait` が見直しの間より
        /// 短ければ見直しは来ず、待ちが落ちる）。
        async fn tick_after(&mut self, at: DateTime<Utc>, wait: Duration) {
            *self.site.now.lock().unwrap() = at;
            pass(wait).await;
            self.reviewed().await;
        }

        /// 壁時計を 1 分ずつ `until` まで進める。
        pub(crate) async fn run_until(&mut self, until: &str) {
            let until = jst(until);
            loop {
                let now = *self.site.now.lock().unwrap();
                if now >= until {
                    break;
                }
                self.tick(now + TimeDelta::minutes(1)).await;
            }
        }
    }

    /// 予定の前に取れていた組を置く（予定を通さず 1 回取る）。
    async fn earlier_set(site: &Site, at: &str, kind: SetKind) -> CompletedSet {
        *site.now.lock().unwrap() = jst(at);
        run_once(&site.pool, &site.config(), kind, &site.clock())
            .await
            .unwrap()
    }

    fn sets(site: &Site) -> Vec<CompletedSet> {
        match scan_sets(&site.sets_dir()) {
            Ok(scan) => scan.sets,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("組の置き場を読めない: {e}"),
        }
    }

    fn taken_at(sets: &[CompletedSet]) -> Vec<DateTime<Utc>> {
        sets.iter().map(|s| s.manifest.taken_at).collect()
    }

    /// 組の置き場の直下に何も無い（取り始めてもいない）か、`expected` 個だけ。
    fn folder_count(site: &Site) -> usize {
        fs::read_dir(site.sets_dir()).map_or(0, Iterator::count)
    }

    // Scenario: 平日の 2:00 に増分の組が取れる
    #[tokio::test]
    async fn st30_sched_weekday_two_oclock_takes_an_incremental() {
        let site = Site::new().await;
        let sunday = earlier_set(&site, "2026-11-29T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:58:00").await;

        server.run_until("2026-11-30T01:59:00").await;
        assert_eq!(sets(&site).len(), 1, "取る時刻の前に取った");
        server.run_until("2026-11-30T02:05:00").await;

        let taken = sets(&site);
        assert_eq!(taken.len(), 2);
        assert_eq!(taken[1].manifest.kind, SetKind::Incremental);
        assert_eq!(
            taken[1].manifest.depends_on.as_deref(),
            Some(sunday.name.as_str())
        );
        assert_eq!(taken[1].manifest.taken_at, jst("2026-11-30T02:00:00"));
    }

    // Scenario: 日曜の 2:00 には完全だけが取れる
    #[tokio::test]
    async fn st30_sched_sunday_takes_only_a_full() {
        let site = Site::new().await;
        earlier_set(&site, "2026-11-28T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-29T01:59:00").await;

        server.run_until("2026-11-29T06:00:00").await;

        let taken = sets(&site);
        assert_eq!(taken.len(), 2);
        assert_eq!(taken[1].manifest.kind, SetKind::Full);
        assert_eq!(taken[1].manifest.taken_at, jst("2026-11-29T02:00:00"));
        assert_eq!(folder_count(&site), 2, "増分も取り始めている");
    }

    // Scenario: 2:00 に止まっていた PC は、起動の 10 分後に取る
    #[tokio::test]
    async fn st30_sched_boot_after_the_hour_waits_ten_minutes() {
        let site = Site::new().await;
        earlier_set(&site, "2026-11-29T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T08:00:00").await;

        server.run_until("2026-11-30T08:09:00").await;
        assert_eq!(folder_count(&site), 1, "8:10 より前に始めた");
        server.run_until("2026-11-30T08:11:00").await;

        let taken = sets(&site);
        assert_eq!(taken.len(), 2);
        let at = taken[1].manifest.taken_at;
        assert!(jst("2026-11-30T08:10:00") <= at && at <= jst("2026-11-30T08:11:00"));
    }

    // Scenario: 眠りから覚めて取る時刻を過ぎていれば、次の見直しで取る
    #[tokio::test]
    async fn st30_sched_wake_after_the_hour_takes_at_the_next_review() {
        let site = Site::new().await;
        earlier_set(&site, "2026-11-29T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:00:00").await;
        assert_eq!(folder_count(&site), 1);

        // 「次の見直し（1 分以内）」: `tokio` の時計を 1 分だけ進めて見直しが来る（code.md R4）
        server
            .tick_after(jst("2026-11-30T09:00:00"), Duration::from_secs(60))
            .await;

        assert_eq!(taken_at(&sets(&site))[1..], [jst("2026-11-30T09:00:00")]);
    }

    // ST30 Task 10: Windows の実地の確かめ（backup-install.sh）が、予定を待たずにサービスに 1 回取らせる差し込み
    #[tokio::test]
    async fn st30_sched_test_hook_takes_one_set_without_waiting_for_the_hour() {
        let site = Site::new().await;
        let mut settings: BTreeMap<String, String> = site.settings();
        settings.insert("ASHIATO_SERVER_TEST_BACKUP_NOW".to_owned(), "1".to_owned());
        let config = site.config_for(Channel::Official, &settings);
        let _hold = freeze();

        // 取る時刻の前でも、組が無ければ最初の見直しで取る
        let mut server = Server::boot_with(
            &site,
            "2026-11-30T00:30:00",
            config,
            MaintenanceLock::default(),
        )
        .await;
        assert_eq!(taken_at(&sets(&site)), [jst("2026-11-30T00:30:00")]);

        // 組ができた後は、いつもの予定どおり（時刻の前には取らない）
        server.run_until("2026-11-30T00:35:00").await;
        assert_eq!(folder_count(&site), 1);
    }

    // ST30 Task 10: Windows の実地の確かめ（backup-install.sh）が、runner の C: の空きに依らずに既定の置き場へ取らせる差し込み
    #[tokio::test]
    async fn st30_sched_test_hook_fixes_the_drive_space() {
        let site = Site::new().await;
        let mut settings: BTreeMap<String, String> = site.settings();
        settings.insert(
            "ASHIATO_SERVER_TEST_BACKUP_SPACE".to_owned(),
            "214748364800:107374182400".to_owned(),
        );
        let config = BackupConfig::from_values(Channel::Official, &settings).unwrap();
        assert_eq!(
            (config.space)(std::path::Path::new("/nowhere")),
            Some(DriveSpace {
                total: 214_748_364_800,
                free: 107_374_182_400,
            })
        );

        // 読めない値は黙って実測に戻さず、設定の誤りにする
        for bad in ["100", "a:1", "1:", "1:2:3"] {
            settings.insert(
                "ASHIATO_SERVER_TEST_BACKUP_SPACE".to_owned(),
                bad.to_owned(),
            );
            let err = BackupConfig::from_values(Channel::Official, &settings).unwrap_err();
            assert!(
                err.to_string().contains("ASHIATO_SERVER_TEST_BACKUP_SPACE"),
                "{bad}: {err}"
            );
        }
    }

    // Scenario: 3 日逃しても、取り直しは 1 回
    #[tokio::test]
    async fn st30_sched_three_missed_days_are_retaken_once() {
        let site = Site::new().await;
        earlier_set(&site, "2026-11-29T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-12-03T08:00:00").await;

        server.run_until("2026-12-03T09:00:00").await;

        assert_eq!(sets(&site).len(), 2);
        assert_eq!(folder_count(&site), 2);
    }

    // Scenario: 日曜の完全を逃したら、次の回は完全
    #[tokio::test]
    async fn st30_sched_missed_sunday_full_is_taken_next() {
        let site = Site::new().await;
        earlier_set(&site, "2026-11-22T02:00:00", SetKind::Full).await;
        let saturday = earlier_set(&site, "2026-11-28T02:00:00", SetKind::Incremental).await;
        assert_eq!(saturday.manifest.kind, SetKind::Incremental);
        let _hold = freeze();
        // 日曜の 2:00 の前から月曜の 2:00 の前まで止まっていた
        let mut server = Server::boot(&site, "2026-11-30T01:50:00").await;
        assert_eq!(sets(&site).len(), 2);

        server.run_until("2026-11-30T02:00:00").await;

        let taken = sets(&site);
        assert_eq!(taken.len(), 3);
        assert_eq!(taken[2].manifest.kind, SetKind::Full);
    }

    // code.md R24: 今日の組があると分かった後は、その日のうちは置き場の組の目録を読み直さない
    #[tokio::test]
    async fn st30_sched_finished_day_does_not_read_the_sets_again() {
        use std::os::unix::fs::PermissionsExt as _;
        let site = Site::new().await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;
        server.run_until("2026-11-30T02:01:00").await;
        assert_eq!(sets(&site).len(), 1);
        // 読めば空に見え、取りにいく
        let lock = |mode| {
            fs::set_permissions(site.sets_dir(), fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o000);
        server.run_until("2026-11-30T03:00:00").await;
        lock(0o700);

        assert_eq!(site.calls("pg_basebackup").len(), 1);
        assert_eq!(site.status().last_failure, None);
        // 次の日は読み直して取る
        server.run_until("2026-12-01T02:01:00").await;
        assert_eq!(sets(&site).len(), 2);
    }

    /// 原本の段の手前で止まる組み立てと、その印の場所。
    fn paused_config(site: &Site) -> (BackupConfig, std::path::PathBuf) {
        let mark = site.path("pause");
        let mut settings: BTreeMap<String, String> = site.settings();
        settings.insert(
            "ASHIATO_SERVER_TEST_BACKUP_PAUSE".to_owned(),
            mark.display().to_string(),
        );
        (site.config_for(Channel::Official, &settings), mark)
    }

    /// 組を書く途中で止まるところまで進める。
    async fn start_a_paused_round(
        site: &Site,
        lock: MaintenanceLock,
    ) -> (Server<'_>, std::path::PathBuf) {
        let (config, mark) = paused_config(site);
        let server = Server::boot_with(site, "2026-11-30T01:59:00", config, lock).await;
        *site.now.lock().unwrap() = jst("2026-11-30T02:00:00");
        pass(POLL).await;
        real_wait("組を書く途中の停止", || mark.exists()).await;
        (server, mark)
    }

    /// 止めた回を先へ進めて、その見直しが終わるまで待つ。
    async fn finish_the_paused_round(server: &mut Server<'_>, mark: &std::path::Path) {
        fs::remove_file(mark).unwrap();
        // 止めている側は 50 ミリ秒ごとに印を見る
        pass(Duration::from_millis(50)).await;
        server.reviewed().await;
    }

    // Scenario: 前の回が走っている間は次を始めない
    #[tokio::test]
    async fn st30_sched_running_round_blocks_the_next() {
        let site = Site::new().await;
        let _hold = freeze();
        let (mut server, mark) = start_a_paused_round(&site, MaintenanceLock::default()).await;

        // 次の日の取る時刻に達し、見直しの間が何度過ぎても始めない
        *site.now.lock().unwrap() = jst("2026-12-01T02:00:00");
        for _ in 0..5 {
            pass(POLL).await;
            real_sleep().await;
        }
        assert_eq!(site.calls("pg_basebackup").len(), 1);
        assert_eq!(folder_count(&site), 1);

        finish_the_paused_round(&mut server, &mark).await;
        assert_eq!(sets(&site).len(), 1);
        // 前の組が終わった後の見直しで 2 つ目が始まる
        pass(POLL).await;
        real_wait("2 つ目の回", || mark.exists()).await;
        finish_the_paused_round(&mut server, &mark).await;
        assert_eq!(sets(&site).len(), 2);
    }

    // Scenario: 取っている途中に予定を変えても、その組は止まらない
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn ch45_sched_schedule_change_during_a_full_round_keeps_the_round() {
        use axum::http::{header, Method, Request, StatusCode};
        use tower::ServiceExt as _;

        // 画面の設定の口は設定のファイルの場所をプロセスの環境から読む（開発の形で起こす）
        let _env_lock = crate::st55_tests::env_lock();
        let _env =
            crate::st55_tests::EnvRestore::save(&["ASHIATO_SERVICE_MODE", "ASHIATO_SETTINGS_PATH"]);
        std::env::remove_var("ASHIATO_SERVICE_MODE");
        std::env::remove_var("ASHIATO_SETTINGS_PATH");
        let site = Site::new().await;
        let (config, _) = paused_config(&site);
        let controls_file = config.controls_file();
        let app = crate::App::for_test(site.pool.clone(), "test-token-0123456789abcdef")
            .with_backup(Some(config));
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let _hold = freeze();
        let (mut server, mark) = start_a_paused_round(&site, MaintenanceLock::default()).await;
        assert!(sets(&site).is_empty(), "組を取っている途中でない");

        let response = crate::router(app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/backup/settings/local")
                    .header(header::COOKIE, &cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(axum::body::Body::from(r#"{"hour":5}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            crate::backup::controls::read(&controls_file).unwrap().hour,
            5
        );

        // 止めていた回を先へ進めると、その組は取れる（同じ予定の仕事のまま）
        finish_the_paused_round(&mut server, &mark).await;
        assert!(!server.task.is_finished(), "予定の仕事が起き直した");
        let taken = sets(&site);
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].manifest.kind, SetKind::Full);
        assert_eq!(site.calls("pg_basebackup").len(), 1);
        assert_eq!(site.status().last_failure, None);
    }

    // Scenario: 更新の途中の印がある間は取らない
    #[tokio::test]
    async fn st30_sched_update_mark_holds_the_round() {
        let site = Site::new().await;
        let mark = site.path("state/update/state.json");
        put(
            &site.path("state"),
            "update/state.json",
            br#"{"stage":"moved"}"#,
        );
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;

        server.run_until("2026-11-30T02:30:00").await;
        assert_eq!(folder_count(&site), 0);
        assert_eq!(site.status().last_failure, None, "待ちは失敗ではない");

        fs::remove_file(mark).unwrap();
        server.run_until("2026-11-30T02:31:00").await;
        assert_eq!(taken_at(&sets(&site)), [jst("2026-11-30T02:31:00")]);
    }

    // Scenario: 夜の書き直しの間はバックアップが待つ
    #[tokio::test]
    async fn st30_sched_backup_waits_for_the_rewrite() {
        let site = Site::new().await;
        let db = crate::testdb::isolated_with_app().await;
        settle(&db.app, &db.owner).await;
        erase_body(&db.owner).await;
        let lock = MaintenanceLock::default();
        let _hold = freeze();
        let mut server =
            Server::boot_with(&site, "2026-11-30T08:00:00", site.config(), lock.clone()).await;
        server.run_until("2026-11-30T08:09:00").await;

        // 表を握って、書き直しを VACUUM FULL の手前で止める（5 秒の錠の待ちの内に放す）
        let mut holder = db.owner.begin().await.unwrap();
        sqlx::query("LOCK TABLE core.event IN ACCESS SHARE MODE")
            .execute(&mut *holder)
            .await
            .unwrap();
        let rewrite = tokio::spawn({
            let (app, lock) = (db.app.clone(), lock.clone());
            async move {
                purge_compaction::run_once(&app, &lock, &|| false, POLL)
                    .await
                    .unwrap()
            }
        });
        real_wait("書き直しの始まり", || lock.try_lock().is_err()).await;
        // 接続を取り終えて表を待つところまで待つ。接続を待つ間に止めた時計を進めると、接続の待ちの
        // 上限が先に来て書き直しが失敗する（code.md R18）
        let started = Instant::now();
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_locks
                  WHERE relation = 'core.event'::regclass AND NOT granted
                    AND database = (SELECT oid FROM pg_database
                                     WHERE datname = current_database()))",
            )
            .fetch_one(&mut *holder)
            .await
            .unwrap();
            if waiting {
                break;
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "書き直しが表を待たない"
            );
            real_sleep().await;
        }

        server.run_until("2026-11-30T08:10:00").await;
        assert!(!rewrite.is_finished(), "書き直しが走っていない");
        assert_eq!(folder_count(&site), 0, "書き直しの間に取り始めた");

        holder.rollback().await.unwrap();
        let results = rewrite.await.unwrap();
        assert!(
            results.iter().all(|r| r.outcome == "rewritten"),
            "{results:?}"
        );
        server.run_until("2026-11-30T08:11:00").await;
        assert_eq!(sets(&site).len(), 1);
    }

    // Scenario: バックアップの間は夜の書き直しが待つ
    #[tokio::test]
    async fn st30_sched_rewrite_waits_for_the_backup() {
        let site = Site::new().await;
        let db = crate::testdb::isolated_with_app().await;
        settle(&db.app, &db.owner).await;
        erase_body(&db.owner).await;
        let lock = MaintenanceLock::default();
        let before = filenodes(&db.owner).await;
        let hold = freeze();
        let (mut server, mark) = start_a_paused_round(&site, lock.clone()).await;
        // この先は書き直しの見直しを本当の時間で回す
        drop(hold);
        tokio::time::resume();
        *site.now.lock().unwrap() = jst("2026-11-30T03:30:00");

        let rewrite = tokio::spawn({
            let (app, lock) = (db.app.clone(), lock.clone());
            async move {
                purge_compaction::run_once(&app, &lock, &|| false, Duration::from_millis(20))
                    .await
                    .unwrap()
            }
        });
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!rewrite.is_finished(), "組を取っている間に書き直した");
        assert_eq!(filenodes(&db.owner).await, before);

        fs::remove_file(mark).unwrap();
        server.reviewed().await;
        let results = rewrite.await.unwrap();
        assert!(
            results.iter().all(|r| r.outcome == "rewritten"),
            "{results:?}"
        );
        assert_eq!(sets(&site).len(), 1);
    }

    fn no_space(site: &Site) {
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 0,
        };
    }

    fn ample_space(site: &Site) {
        *site.space.lock().unwrap() = DriveSpace {
            total: 1000 * GIB,
            free: 900 * GIB,
        };
    }

    // Scenario: 失敗した回の後、1 時間は次を始めない
    #[tokio::test]
    async fn st30_sched_failed_round_waits_an_hour() {
        let site = Site::new().await;
        no_space(&site);
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;
        server.run_until("2026-11-30T02:00:00").await;
        let failure = site.status().last_failure.unwrap();
        assert_eq!(failure.reason, FailureReason::NoSpace);
        assert_eq!(failure.at, jst("2026-11-30T02:00:00"));
        ample_space(&site);

        server.run_until("2026-11-30T02:59:00").await;
        assert_eq!(folder_count(&site), 0);
        assert_eq!(site.status().last_failure.unwrap(), failure);

        server.run_until("2026-11-30T03:00:00").await;
        assert_eq!(taken_at(&sets(&site)), [jst("2026-11-30T03:00:00")]);
    }

    // Scenario: 1 日に 3 回失敗したら、次の日まで取らない
    #[tokio::test]
    async fn st30_sched_three_failures_stop_until_the_next_day() {
        let site = Site::new().await;
        site.tool_file("mode", "copy-fail");
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;
        server.run_until("2026-11-30T04:00:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        site.tool_file("mode", "ok");

        server.run_until("2026-12-01T01:59:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        assert_eq!(sets(&site).len(), 0);

        server.run_until("2026-12-01T02:00:00").await;
        assert_eq!(taken_at(&sets(&site)), [jst("2026-12-01T02:00:00")]);
    }

    // 起き直しても、その日の失敗の回数と間は数え直さない（D33）
    #[tokio::test]
    async fn st30_sched_restart_keeps_the_failures_of_the_day() {
        let site = Site::new().await;
        site.tool_file("mode", "copy-fail");
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;
        server.run_until("2026-11-30T03:00:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 2);
        drop(server);

        // 起き直し（起動の待ちを過ぎても、前の失敗から 1 時間は始めない）
        let mut server = Server::boot(&site, "2026-11-30T03:30:00").await;
        server.run_until("2026-11-30T03:59:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 2);
        server.run_until("2026-11-30T04:00:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        drop(server);

        let mut server = Server::boot(&site, "2026-11-30T09:00:00").await;
        server.run_until("2026-11-30T09:30:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3, "4 回目を始めた");
        assert_eq!(site.status().recent_failures.len(), 3);
    }

    // 状態の記録を書けなくても、失敗の回数は数える（毎分やり直さない）
    #[tokio::test]
    async fn st30_sched_unwritable_status_still_spaces_the_attempts() {
        let site = Site::new().await;
        site.tool_file("mode", "copy-fail");
        // 状態の記録の場所にフォルダを置いて、書けなくする
        fs::create_dir_all(site.path("state/backups/status.json/blocked")).unwrap();
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;

        server.run_until("2026-11-30T02:59:00").await;

        assert_eq!(site.calls("pg_basebackup").len(), 1);
    }

    // Scenario: 時計が前回の成功より前でも取る
    #[tokio::test]
    async fn st30_sched_clock_behind_the_last_success_still_takes() {
        let site = Site::new().await;
        earlier_set(&site, "2026-12-01T02:00:00", SetKind::Full).await;
        let _hold = freeze();
        let mut server = Server::boot(&site, "2026-11-30T01:59:00").await;

        server.run_until("2026-11-30T02:00:00").await;

        let taken = sets(&site);
        assert_eq!(taken.len(), 2);
        assert_eq!(taken[1].manifest.taken_at, jst("2026-11-30T02:00:00"));
    }

    // Scenario: 開発版は 2:30 に取る
    #[tokio::test]
    async fn st30_sched_dev_channel_takes_at_half_past_two() {
        let site = Site::new().await;
        let config = site.config_for(Channel::Dev, &site.settings());
        let sets_dir = config.sets_dir.clone();
        let _hold = freeze();
        let mut server = Server::boot_with(
            &site,
            "2026-11-30T01:59:00",
            config,
            MaintenanceLock::default(),
        )
        .await;

        server.run_until("2026-11-30T02:29:00").await;
        assert!(!sets_dir.exists(), "2:30 の前に取り始めた");
        server.run_until("2026-11-30T02:30:00").await;

        assert_eq!(
            taken_at(&scan_sets(&sets_dir).unwrap().sets),
            [jst("2026-11-30T02:30:00")]
        );
    }

    // Scenario: 正式版の組は backups\sets に、開発版の組は backups\sets-dev に置かれる
    #[tokio::test]
    async fn st30_sched_each_channel_has_its_own_place() {
        let site = Site::new().await;
        let _hold = freeze();
        for channel in [Channel::Official, Channel::Dev] {
            let config = site.config_for(channel, &site.settings());
            let mut server = Server::boot_with(
                &site,
                "2026-11-30T01:59:00",
                config,
                MaintenanceLock::default(),
            )
            .await;
            server.run_until("2026-11-30T02:30:00").await;
        }

        for (place, status, channel) in [
            ("state/backups/sets", "status.json", Channel::Official),
            ("state/backups/sets-dev", "status-dev.json", Channel::Dev),
        ] {
            let taken = scan_sets(&site.path(place)).unwrap().sets;
            assert_eq!(taken.len(), 1, "{place}");
            assert!(site.path("state/backups").join(status).is_file());
            let config = site.config_for(channel, &site.settings());
            assert_eq!(
                read_status(&config).last_success.unwrap().name,
                taken[0].name.as_str()
            );
        }
    }

    // `ASHIATO_BACKUP=off` は予定の仕事を起こさない（開発と確認の使い捨ての DB）
    #[tokio::test]
    async fn st30_sched_off_switch_starts_nothing() {
        let site = Site::new().await;
        let start = |switch: Option<&str>| {
            let mut settings = site.settings();
            if let Some(value) = switch {
                settings.insert("ASHIATO_BACKUP".to_owned(), value.to_owned());
            }
            crate::backup::start(
                site.pool.clone(),
                Channel::Official,
                &settings,
                MaintenanceLock::default(),
                site.clock(),
            )
        };
        assert!(matches!(
            start(Some("off")).state,
            crate::backup::BackupState::Off
        ));
        let started = start(None);
        assert!(matches!(
            started.state,
            crate::backup::BackupState::Running(_)
        ));
        started.task().expect("指定が無ければ起こす").abort();
    }
}

/// 状態の口 `GET /backup-status` とログ（Task 6）。画面のログインで本物の router を叩く。道具は偽物。
#[cfg(unix)]
mod status {
    use std::fs;
    use std::path::Path;

    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use chrono::{DateTime, TimeDelta, Utc};
    use http_body_util::BodyExt as _;
    use serde_json::{json, Value};
    use tower::ServiceExt as _;

    use super::run::Site;
    use super::{put, tree};
    use crate::backup::plan::{SetKind, GIB};
    use crate::backup::run::{run_once, DriveSpace, FailureReason};

    const TOKEN: &str = "token-for-test-0123456789";

    pub(super) fn app_of(site: &Site, pool: sqlx::PgPool) -> crate::App {
        crate::App::for_test(pool, TOKEN).with_backup(Some(site.config()))
    }

    async fn send(app: &crate::App, request: Request<Body>) -> (StatusCode, String) {
        let response = crate::router(app.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    fn get_status() -> axum::http::request::Builder {
        Request::builder().uri("/backup-status")
    }

    /// ログインした画面の口で状態を読む。
    pub(super) async fn read(app: &crate::App) -> Value {
        let cookie = crate::testdb::web_cookie(app, app.web_password_for_test()).await;
        let request = get_status()
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let (status, body) = send(app, request).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    /// 壁時計を日本時間の `at` にして 1 回取る。
    async fn round_at(site: &Site, at: &str, kind: SetKind) -> Result<(), FailureReason> {
        *site.now.lock().unwrap() = jst(at);
        run_once(&site.pool, &site.config(), kind, &site.clock())
            .await
            .map(drop)
    }

    fn jst(text: &str) -> DateTime<Utc> {
        format!("{text}+09:00").parse().unwrap()
    }

    fn at_of(value: &Value) -> DateTime<Utc> {
        value["at"].as_str().unwrap().parse().unwrap()
    }

    /// この試験が出した、バックアップの回のログの行。受け手はプロセス全体なので試験の名前で選ぶ。
    pub(super) fn backup_lines() -> Vec<String> {
        let me = format!(" {} ", std::thread::current().name().unwrap());
        let captured = crate::archive_flow_tests::captured_log().0.lock().unwrap();
        String::from_utf8_lossy(&captured)
            .lines()
            .filter(|line| line.contains(&me) && line.contains("kind=\"backup\""))
            .map(str::to_owned)
            .collect()
    }

    // Scenario: 取れた後に状態を読むと最後の時刻と種類が出る
    #[tokio::test]
    async fn st30_status_after_a_set_shows_its_time_and_kind() {
        let site = Site::new().await;
        round_at(&site, "2026-11-29T02:00:00", SetKind::Full)
            .await
            .unwrap();
        round_at(&site, "2026-11-30T02:00:00", SetKind::Incremental)
            .await
            .unwrap();

        let status = read(&app_of(&site, site.pool.clone())).await;

        let last = &status["last_success"];
        let at = at_of(last);
        assert!(
            (jst("2026-11-30T02:00:00")..=jst("2026-11-30T02:01:00")).contains(&at),
            "{at}"
        );
        assert_eq!(last["kind"], "incremental");
        assert_eq!(last["place"], "default");
        assert_eq!(status["last_failure"], Value::Null);
        assert_eq!(status["retention_skipped"], Value::Null);
        assert_eq!(status["chosen_unavailable"], Value::Null);
    }

    // Scenario: 状態の口に、次の予定の時刻が出る
    #[tokio::test]
    async fn ch45_status_endpoint_reports_next_due() {
        let site = Site::new().await;
        let status = read(&app_of(&site, site.pool.clone())).await;
        assert_eq!(status["local"]["enabled"], true);
        assert!(status["local"]["next_due"].is_string());
    }

    // Scenario: 切っている間は、次の予定の時刻が空で、切った時刻が出る
    #[tokio::test]
    async fn ch45_status_endpoint_reports_disabled_times() {
        let site = Site::new().await;
        let mut controls = crate::backup::controls::Controls::default();
        controls.local.enabled = false;
        controls.local.off_since = Some("2026-11-30T00:00:00Z".parse().unwrap());
        controls.offsite.enabled = false;
        controls.offsite.off_since = controls.local.off_since;
        crate::backup::controls::write(&site.config().controls_file(), &controls).unwrap();
        let status = read(&app_of(&site, site.pool.clone())).await;
        assert_eq!(status["local"]["enabled"], false);
        assert_eq!(status["local"]["next_due"], Value::Null);
        assert_eq!(status["local"]["off_since"], "2026-11-30T00:00:00Z");
        assert_eq!(status["offsite"]["enabled"], false);
        assert_eq!(status["offsite"]["off_since"], "2026-11-30T00:00:00Z");
    }

    // Scenario: 保持だけの回の結果が状態に出る
    #[tokio::test]
    async fn ch45_status_endpoint_reports_retention_only_result() {
        let site = Site::new().await;
        fs::create_dir_all(site.config().status_file().parent().unwrap()).unwrap();
        fs::write(
            site.config().status_file(),
            json!({
                "last_retention_only": {
                    "at": "2026-11-30T02:00:00Z",
                    "deleted": 3,
                    "reason": null
                }
            })
            .to_string(),
        )
        .unwrap();
        let status = read(&app_of(&site, site.pool.clone())).await;
        assert_eq!(status["local"]["last_retention_only"]["deleted"], 3);
        assert_eq!(
            status["local"]["last_retention_only"]["reason"],
            Value::Null
        );
    }

    // Scenario: 今すぐの求めを待っている間は、状態にそう出る
    #[tokio::test]
    async fn ch45_status_endpoint_reports_now_pending() {
        let site = Site::new().await;
        let app = app_of(&site, site.pool.clone());
        let _guard = app.backup_now.try_start().unwrap();
        let status = read(&app).await;
        assert_eq!(status["local"]["taking"], Value::Null);
        assert_eq!(status["local"]["now_pending"], true);
    }

    /// 組のフォルダの中の全部のファイルの大きさの和。
    fn bytes_of(dir: &Path) -> u64 {
        tree(dir)
            .iter()
            .map(|rel| fs::metadata(dir.join(rel)).unwrap().len())
            .sum()
    }

    // Scenario: 状態の組の数と大きさの合計は、置き場の組と合う
    #[tokio::test]
    async fn st30_status_counts_and_sizes_the_sets_with_a_manifest() {
        let site = Site::new().await;
        put(&site.path("state/media"), "2026/11/a.jpg", b"aaa");
        site.taken(SetKind::Full).await;
        put(&site.path("state/media"), "2026/11/b.jpg", b"bbbbbbb");
        site.taken(SetKind::Incremental).await;
        site.taken(SetKind::Full).await;
        // 目録の無い組（書きかけの形と、目録を外された形）
        put(
            &site.sets_dir(),
            "20261101T000000Z-full.part/db/base",
            b"part",
        );
        put(
            &site.sets_dir(),
            "20261102T000000Z-full/db/base",
            b"no manifest",
        );
        let counted: Vec<String> = site
            .folders()
            .into_iter()
            .filter(|name| site.sets_dir().join(name).join("manifest.json").is_file())
            .collect();
        assert_eq!((counted.len(), site.folders().len()), (3, 5));
        let bytes: u64 = counted
            .iter()
            .map(|name| bytes_of(&site.sets_dir().join(name)))
            .sum();

        let status = read(&app_of(&site, site.pool.clone())).await;

        assert_eq!(status["sets"], json!({ "count": 3, "bytes": bytes }));
    }

    // code.md R31: 数え終えた組は、目録が変わらない限り歩き直さない。増えた組・消えた組は次の要求に出る
    #[tokio::test]
    async fn st30_status_counted_sets_are_not_walked_again() {
        let site = Site::new().await;
        round_at(&site, "2026-11-29T02:00:00", SetKind::Full)
            .await
            .unwrap();
        let app = app_of(&site, site.pool.clone());
        let first = read(&app).await["sets"].clone();
        let dir = fs::read_dir(site.sets_dir()).unwrap().next().unwrap();
        let dir = dir.unwrap().path();
        assert_eq!(first["bytes"], bytes_of(&dir));
        // 歩き直せば大きさが増える
        put(&dir, "db/extra", b"extra");
        assert_eq!(read(&app).await["sets"], first);

        round_at(&site, "2026-11-30T02:00:00", SetKind::Incremental)
            .await
            .unwrap();
        assert_eq!(read(&app).await["sets"]["count"], 2);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read(&app).await["sets"]["count"], 1);
    }

    // code.md R33: 目録を一時的に読めなかった組は、読めるようになれば次の要求で数える
    #[tokio::test]
    async fn st30_status_set_unreadable_once_is_counted_again() {
        use std::os::unix::fs::PermissionsExt as _;
        let site = Site::new().await;
        let set = site.taken(SetKind::Full).await;
        let manifest = site
            .sets_dir()
            .join(set.name.as_str())
            .join("manifest.json");
        let app = app_of(&site, site.pool.clone());
        // 読む許可は、目録の時刻と大きさを変えない
        let lock = |mode| {
            fs::set_permissions(&manifest, fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o000);
        assert_eq!(read(&app).await["sets"]["count"], 0);
        lock(0o600);

        assert_eq!(read(&app).await["sets"]["count"], 1);
    }

    // Scenario: ログインしていなければ状態を読めない
    #[tokio::test]
    async fn st30_status_requires_the_web_login() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        let app = app_of(&site, site.pool.clone());

        let (status, body) = send(&app, get_status().body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(!body.contains("last_success"), "{body}");

        let collector = get_status()
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .body(Body::empty())
            .unwrap();
        let (status, body) = send(&app, collector).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(!body.contains("last_success"), "{body}");
    }

    // Scenario: 失敗の状態とログは決まった語だけを持つ
    #[tokio::test]
    async fn st30_status_failure_carries_only_the_fixed_word() {
        let site = Site::new().await;
        let _ = crate::archive_flow_tests::captured_log();
        const LEAKS: [&str; 4] = [
            "violates unique constraint \"st30_status_leak\"",
            "祇園の旅館を検索",
            "35.011600,135.768100",
            "IMG_20261129_secret.jpg",
        ];
        site.tool_file(
            "stderr",
            &format!(
                "ERROR:  duplicate key value {}\nDETAIL:  Key (raw)=({} {}) in {}\n",
                LEAKS[0], LEAKS[1], LEAKS[2], LEAKS[3]
            ),
        );
        site.tool_file("mode", "copy-fail");
        assert_eq!(
            site.take(SetKind::Full).await.unwrap_err(),
            FailureReason::DbCopyFailed
        );

        let app = app_of(&site, site.pool.clone());
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let request = get_status()
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let (code, body) = send(&app, request).await;
        let line = backup_lines().pop().expect("バックアップのログの行が無い");

        assert_eq!(code, StatusCode::OK);
        let status: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(status["last_failure"]["reason"], "db_copy_failed");
        assert!(line.contains("reason=\"db_copy_failed\""), "{line}");
        let log =
            String::from_utf8_lossy(&crate::archive_flow_tests::captured_log().0.lock().unwrap())
                .into_owned();
        for leak in LEAKS {
            assert!(!body.contains(leak), "{leak} が状態に出た");
            assert!(!log.contains(leak), "{leak} がログに出た");
        }
    }

    // Scenario: 取れた回・失敗した回・消さなかった回は、ログに 1 行ずつ残る
    #[tokio::test]
    async fn st30_status_each_outcome_leaves_one_log_line() {
        let site = Site::new().await;
        let _ = crate::archive_flow_tests::captured_log();
        round_at(&site, "2026-11-30T02:00:00", SetKind::Full)
            .await
            .unwrap();
        // 3 日先へ進んだ回で空きが無い: 失敗と、消さなかったことが 1 つずつ起きる
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 0,
        };
        *site.now.lock().unwrap() = jst("2026-11-30T02:00:00") + TimeDelta::days(3);
        assert_eq!(
            run_once(
                &site.pool,
                &site.config(),
                SetKind::Incremental,
                &site.clock()
            )
            .await
            .unwrap_err(),
            FailureReason::NoSpace
        );

        let lines = backup_lines();

        assert_eq!(lines.len(), 3, "{lines:?}");
        for (line, word) in lines.iter().zip(["taken", "no_space", "clock_ahead"]) {
            assert!(line.contains(&format!("reason=\"{word}\"")), "{line}");
        }
        let status = read(&app_of(&site, site.pool.clone())).await;
        assert_eq!(status["last_failure"]["reason"], "no_space");
        assert_eq!(status["retention_skipped"]["reason"], "clock_ahead");
        assert_eq!(
            at_of(&status["retention_skipped"]),
            jst("2026-12-03T02:00:00")
        );
    }

    #[tokio::test]
    async fn st30_status_unreadable_record_leaves_its_fields_empty() {
        let site = Site::new().await;
        site.taken(SetKind::Full).await;
        let record = site.config().status_file();
        let written = fs::read_to_string(&record).unwrap();
        let app = app_of(&site, site.pool.clone());
        assert_ne!(read(&app).await["last_success"], Value::Null);
        // 中身は正しいまま 1 MB を超えさせる
        let oversized = format!("{written}{}", " ".repeat(1024 * 1024));

        for body in ["{broken".to_owned(), oversized] {
            fs::write(&record, body).unwrap();

            let status = read(&app).await;

            for field in ["last_success", "last_failure", "retention_skipped"] {
                assert_eq!(status[field], Value::Null, "{field}");
            }
            assert_eq!(status["sets"]["count"], 1);
        }
    }

    #[tokio::test]
    async fn st30_status_counts_pending_shapes_without_a_copy() {
        let site = Site::new().await;
        let db = crate::testdb::isolated_with_app().await;
        let user = uuid::Uuid::new_v4();
        let copy = |name: &str| site.path("state/archive-copies").join(name);
        // (確認待ち, 目録の写しの中身のハッシュ, 確認待ちが中身のハッシュを持つか, 写しのファイルがあるか)
        let pending = [
            ("kept-by-hash", Some("h1"), true, true),
            ("kept-by-archive", Some("h2"), false, true),
            ("removed", Some("h3"), true, false),
            ("not-listed", None, true, false),
        ];
        // 在るか確かめられない場所（長すぎる名前）も、在る写しの前と後に指す。在る写しが 1 つあれば数を
        // 失わない（code.md R41）
        let unknown = |hash: &'static str| {
            sqlx::query(
                "INSERT INTO core.archive_file
                   (sha256, user_id, inner_path, stored_path, archive_sha256)
                 VALUES ($1, $2, 'kept-by-archive', $3, 'archive')",
            )
            .bind(hash)
            .bind(user)
            .bind(copy(&"x".repeat(300)).display().to_string())
            .execute(&db.owner)
        };
        unknown("h0").await.unwrap();
        for (inner, hash, by_hash, present) in pending {
            sqlx::query(
                "INSERT INTO core.archive_pending_shape
                   (user_id, sha256, inner_path, shape_hash, shape, file_sha256)
                 VALUES ($1, 'archive', $2, 'shape', '{}', $3)",
            )
            .bind(user)
            .bind(inner)
            .bind(hash.filter(|_| by_hash))
            .execute(&db.owner)
            .await
            .unwrap();
            let Some(hash) = hash else { continue };
            sqlx::query(
                "INSERT INTO core.archive_file
                   (sha256, user_id, inner_path, stored_path, archive_sha256)
                 VALUES ($1, $2, $3, $4, 'archive')",
            )
            .bind(hash)
            .bind(user)
            .bind(inner)
            .bind(copy(hash).to_str().unwrap())
            .execute(&db.owner)
            .await
            .unwrap();
            if present {
                fs::write(copy(hash), b"copy").unwrap();
            }
        }

        unknown("h9").await.unwrap();

        let status = read(&app_of(&site, db.app.clone())).await;

        assert_eq!(status["missing_archive_copies"], 2);

        // どの写しも在ると言えない件があれば、数えない
        fs::remove_file(copy("h2")).unwrap();
        let status = read(&app_of(&site, db.app.clone())).await;
        assert_eq!(status["missing_archive_copies"], serde_json::Value::Null);
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM core.archive_pending_shape")
            .fetch_one(&db.owner)
            .await
            .unwrap();
        assert_eq!(left, 4, "確認待ちが消えた");
    }
}

/// 既定の置き場と選んだ置き場（Task 11）。2 つの置き場は `$TMPDIR` の下の 2 つのフォルダ。道具は偽物。
#[cfg(unix)]
mod place {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use ashiato_build_stamp::Channel;
    use chrono::{DateTime, Days, NaiveDate, TimeDelta, Utc};
    use serde_json::{json, Value};

    use super::run::Site;
    use super::sched::{freeze, jst, Server};
    use super::status::{app_of, backup_lines, read};
    use super::{put, sha};
    use crate::backup::plan::{Place, SetKind, SetName, GIB};
    use crate::backup::run::{
        clean_leftovers, finish, run_once, scan_sets, CompletedSet, DriveSpace, FailureReason,
        PlaceAt,
    };

    const FIRST: &str = "0123456789abcdef0123456789abcdef";
    const SECOND: &str = "fedcba9876543210fedcba9876543210";
    const THIRD: &str = "00112233445566778899aabbccddeeff";

    fn folder(site: &Site, name: &str) -> PathBuf {
        site.path("external").join(name)
    }

    fn sets_under(site: &Site, name: &str) -> PathBuf {
        folder(site, name).join("ashiato-backups/sets")
    }

    /// インストーラがする形: 組の置き場と印を置き、設定に選んだフォルダと印を書く。返すのは組の置き場。
    fn choose(site: &Site, name: &str, id: &str) -> PathBuf {
        let sets = sets_under(site, name);
        put(
            &sets,
            "place.json",
            json!({ "id": id }).to_string().as_bytes(),
        );
        *site.chosen.lock().unwrap() = Some((folder(site, name), id.to_owned()));
        sets
    }

    /// 外付けを外す。
    fn unplug(site: &Site, name: &str) {
        fs::rename(folder(site, name), site.path("unplugged")).unwrap();
    }

    /// 外した外付けを挿し直す。
    fn plug(site: &Site, name: &str) {
        fs::rename(site.path("unplugged"), folder(site, name)).unwrap();
    }

    fn taken_in(dir: &Path) -> Vec<CompletedSet> {
        match scan_sets(dir) {
            Ok(scan) => scan.sets,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("組の置き場を読めない: {e}"),
        }
    }

    fn names_in(dir: &Path) -> Vec<String> {
        taken_in(dir)
            .iter()
            .map(|s| s.name.as_str().to_owned())
            .collect()
    }

    /// フォルダの下の全部（空のフォルダも）。ファイルは中身つき。
    fn snapshot(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut out = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    out.push((path.clone(), None));
                    pending.push(path);
                } else {
                    out.push((path.clone(), Some(fs::read(&path).unwrap())));
                }
            }
        }
        out.sort();
        out
    }

    async fn round_at(
        site: &Site,
        at: DateTime<Utc>,
        kind: SetKind,
    ) -> Result<CompletedSet, FailureReason> {
        *site.now.lock().unwrap() = at;
        run_once(&site.pool, &site.config(), kind, &site.clock()).await
    }

    /// 日本時間の `date` の 2:00。
    fn at_two(date: NaiveDate) -> DateTime<Utc> {
        format!("{date}T02:00:00+09:00").parse().unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn before(date: NaiveDate, days: u64) -> NaiveDate {
        date.checked_sub_days(Days::new(days)).unwrap()
    }

    /// `from` から `until` まで毎日 2:00 の組を、印 `mark` を持つ形で置き場に置く。最初と日曜は完全。
    fn lay_daily(
        dir: &Path,
        mark: &str,
        first_seq: u64,
        from: NaiveDate,
        until: NaiveDate,
    ) -> Vec<(NaiveDate, String)> {
        use chrono::{Datelike as _, Weekday};
        let db = br#"{"WAL-Ranges":[{"End-LSN":"0/0"}]}"#;
        let mut laid: Vec<(NaiveDate, String)> = Vec::new();
        let mut date = from;
        while date <= until {
            let full = laid.is_empty() || date.weekday() == Weekday::Sun;
            let kind = if full {
                SetKind::Full
            } else {
                SetKind::Incremental
            };
            let name = SetName::new(at_two(date), kind).as_str().to_owned();
            let manifest = json!({
                "kind": kind,
                "seq": first_seq + laid.len() as u64,
                "depends_on": if full { None } else { laid.last().map(|(_, n)| n.clone()) },
                "taken_at": at_two(date),
                "db_manifest_sha256": sha(db),
                "place": mark,
                "media": { "files": [], "added": [], "removed": [] },
                "archive_copy": { "files": [], "added": [], "removed": [] },
                "skipped_links": 0,
            });
            let set = dir.join(&name);
            put(&set, "db/backup_manifest", db);
            put(&set, "manifest.json", manifest.to_string().as_bytes());
            laid.push((date, name));
            date = date.succ_opt().unwrap();
        }
        laid
    }

    fn names(laid: &[(NaiveDate, String)], dates: impl Fn(NaiveDate) -> bool) -> Vec<String> {
        laid.iter()
            .filter(|(date, _)| dates(*date))
            .map(|(_, name)| name.clone())
            .collect()
    }

    fn assert_present(dir: &Path, expected: &[String]) {
        assert!(!expected.is_empty(), "確かめる組が無い");
        for name in expected {
            assert!(
                dir.join(name).join("manifest.json").is_file(),
                "{name} が消えている"
            );
        }
    }

    fn assert_absent(dir: &Path, expected: &[String]) {
        assert!(!expected.is_empty(), "確かめる組が無い");
        for name in expected {
            assert!(!dir.join(name).exists(), "{name} が残っている");
        }
    }

    async fn status_of(site: &Site) -> Value {
        read(&app_of(site, site.pool.clone())).await
    }

    fn time_in(value: &Value) -> DateTime<Utc> {
        value["at"].as_str().unwrap().parse().unwrap()
    }

    fn assert_in_the_two_oclock_minute(value: &Value, date: &str) {
        let at = time_in(value);
        assert!(
            (jst(&format!("{date}T02:00:00"))..=jst(&format!("{date}T02:01:00"))).contains(&at),
            "{at}"
        );
    }

    fn fill_drive(site: &Site) {
        *site.space.lock().unwrap() = DriveSpace {
            total: 100 * GIB,
            free: 0,
        };
    }

    /// 予定の仕事で 1:59 に起こして 2:00 の回を終えて返す。
    async fn through_two_oclock<'a>(site: &'a Site, date: &str) -> Server<'a> {
        let mut server = Server::boot(site, &format!("{date}T01:59:00")).await;
        server.run_until(&format!("{date}T02:00:00")).await;
        server
    }

    // Scenario: 選んだ置き場があれば、組はそこに置かれる
    #[tokio::test]
    async fn st30_place_chosen_place_receives_the_set() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let _hold = freeze();

        let _server = through_two_oclock(&site, "2026-11-30").await;

        let taken = taken_in(&chosen);
        assert_eq!(taken.len(), 1);
        assert!(chosen.join(taken[0].name.as_str()).join("db").is_dir());
        assert!(taken_in(&site.sets_dir()).is_empty());
    }

    // code.md R50: 書き込みの試しの名前にフォルダが残っていても、選んだ置き場を塞がない
    #[tokio::test]
    async fn st30_place_leftover_write_test_folder_does_not_shut_the_place() {
        let site = Site::new().await;
        let sets = choose(&site, "keep", FIRST);
        put(&sets, "write-test.tmp/x", b"x");

        let set = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        assert_eq!(names_in(&sets), [set.name.as_str()]);
        assert!(!sets.join("write-test.tmp").exists());
    }

    // code.md R50: 消せない試しの残りは、届かない理由と分けてログに残す
    #[tokio::test]
    async fn st30_place_stuck_write_test_is_logged() {
        let site = Site::new().await;
        let _ = crate::archive_flow_tests::captured_log();
        let sets = choose(&site, "keep", FIRST);
        let stuck = sets.join("write-test.tmp");
        put(&stuck, "locked/x", b"x");
        let lock = |mode| {
            fs::set_permissions(stuck.join("locked"), fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o500);

        let result = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full).await;

        lock(0o700);
        result.unwrap();
        assert!(names_in(&sets).is_empty(), "書けない置き場に書いた");
        // 試しは別のスレッドで走るので、この試験だけが出す語で探す
        let captured = crate::archive_flow_tests::captured_log().0.lock().unwrap();
        assert!(String::from_utf8_lossy(&captured).contains("kind=\"backup_write_test_stuck\""));
    }

    /// この試験のスレッドが出した `backup_config` のログの行。
    fn config_lines() -> Vec<String> {
        let me = format!(" {} ", std::thread::current().name().unwrap());
        let captured = crate::archive_flow_tests::captured_log().0.lock().unwrap();
        String::from_utf8_lossy(&captured)
            .lines()
            .filter(|line| line.contains(&me) && line.contains("kind=\"backup_config\""))
            .map(str::to_owned)
            .collect()
    }

    // code.md R51: 設定に選んだ置き場の印が無い回は、外付けを外した回と分けて理由をログに残す
    #[tokio::test]
    async fn st30_place_missing_id_in_the_settings_is_logged_apart_from_unplugged() {
        let site = Site::new().await;
        let _ = crate::archive_flow_tests::captured_log();
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        assert!(config_lines().is_empty(), "外した回を設定の誤りとした");
        plug(&site, "keep");
        let mut settings = site.settings();
        settings.remove("ASHIATO_BACKUP_CHOSEN_ID");
        let config = site.config_for(Channel::Official, &settings);
        *site.now.lock().unwrap() = jst("2026-12-01T02:00:00");

        run_once(&site.pool, &config, SetKind::Full, &site.clock())
            .await
            .unwrap();

        let lines = config_lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("reason=\"chosen_id_missing\""),
            "{lines:?}"
        );
    }

    // Scenario: 選んだ置き場に届かない回は、既定の置き場に完全を取る
    #[tokio::test]
    async fn st30_place_unreachable_takes_a_full_into_the_default_place() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        let _hold = freeze();

        let _server = through_two_oclock(&site, "2026-11-30").await;

        let taken = taken_in(&site.sets_dir());
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].manifest.kind, SetKind::Full);
        assert!(!folder(&site, "keep").exists(), "選んだフォルダを作った");
    }

    // Scenario: 選んだ置き場に届かなかった時刻が、状態とログに出る
    #[tokio::test]
    async fn st30_place_unreachable_round_is_in_the_status_and_the_log() {
        let site = Site::new().await;
        let _ = crate::archive_flow_tests::captured_log();
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        let status = status_of(&site).await;
        assert_in_the_two_oclock_minute(&status["chosen_unavailable"], "2026-11-30");
        let line = backup_lines().pop().expect("バックアップのログの行が無い");
        assert!(line.contains("reason=\"chosen_unavailable\""), "{line}");
    }

    // Scenario: 選んだ置き場に届かず既定の置き場に取れた回は、失敗に数えない
    #[tokio::test]
    async fn st30_place_unreachable_round_is_not_a_failure() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        site.tool_file("mode", "copy-fail");
        assert!(round_at(&site, jst("2026-11-29T02:00:00"), SetKind::Full)
            .await
            .is_err());
        site.tool_file("mode", "ok");
        let previous = status_of(&site).await["last_failure"].clone();
        assert_eq!(previous["reason"], "db_copy_failed");
        unplug(&site, "keep");

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        let status = status_of(&site).await;
        assert_eq!(status["last_failure"], previous);
        assert_eq!(status["last_success"]["place"], "default");
    }

    /// 書きを断らせる。落とすと戻す（一時の場所を消せるように）。
    struct ReadOnly(PathBuf);

    impl ReadOnly {
        fn new(dir: PathBuf) -> Self {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
            assert!(
                fs::write(dir.join("denied"), b"").is_err(),
                "権限で書きを断れない利用者（root）で走っている"
            );
            Self(dir)
        }
    }

    impl Drop for ReadOnly {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        }
    }

    // Scenario: 印は合うが書けない選んだ置き場には届かないとみなす
    #[tokio::test]
    async fn st30_place_unwritable_chosen_place_is_unreachable() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let before = snapshot(&chosen);
        let _denied = ReadOnly::new(chosen.clone());

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
        assert_eq!(snapshot(&chosen), before);
        assert_in_the_two_oclock_minute(
            &status_of(&site).await["chosen_unavailable"],
            "2026-11-30",
        );
    }

    // 書けるかの試しは、置き場に置かれたリンクの先を書き換えない
    #[tokio::test]
    async fn st30_place_write_test_never_follows_a_link() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let victim = site.path("victim");
        fs::write(&victim, b"untouched").unwrap();
        std::os::unix::fs::symlink(&victim, chosen.join("write-test.tmp")).unwrap();

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        assert_eq!(fs::read(&victim).unwrap(), b"untouched");
        // リンクは片付けて、そのまま選んだ置き場に取る
        assert_eq!(taken_in(&chosen).len(), 1);
        assert!(chosen.join("write-test.tmp").symlink_metadata().is_err());
    }

    // Scenario: 選んだ置き場に届かず、既定の置き場の空きも足りなければ、どちらも残る
    #[tokio::test]
    async fn st30_place_unreachable_without_room_records_both() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        fill_drive(&site);

        let result = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full).await;

        assert_eq!(result.unwrap_err(), FailureReason::NoSpace);
        assert!(taken_in(&site.sets_dir()).is_empty());
        let status = status_of(&site).await;
        assert_eq!(status["last_failure"]["reason"], "no_space");
        assert_in_the_two_oclock_minute(&status["chosen_unavailable"], "2026-11-30");
    }

    // Scenario: 既定の置き場に取った日に外付けが戻ると、その日のうちに選んだ置き場へ 1 回だけ取る
    #[tokio::test]
    async fn st30_place_returned_drive_gets_one_set_that_day() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
        server.run_until("2026-11-30T09:59:00").await;
        plug(&site, "keep");

        server.run_until("2026-11-30T23:59:00").await;

        assert_eq!(taken_in(&chosen).len(), 1);
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
    }

    // Scenario: 選んだ置き場にその日の組があれば、その日はもう取らない
    #[tokio::test]
    async fn st30_place_set_in_the_chosen_place_ends_the_day() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let _hold = freeze();
        drop(through_two_oclock(&site, "2026-11-30").await);
        assert_eq!(taken_in(&chosen).len(), 1);
        unplug(&site, "keep");

        let mut server = Server::boot(&site, "2026-11-30T10:00:00").await;
        server.run_until("2026-11-30T23:59:00").await;

        assert!(taken_in(&site.sets_dir()).is_empty());
        assert_eq!(site.calls("pg_basebackup").len(), 1);
    }

    // Scenario: 外付けが戻った日の 1 回が失敗したら、1 時間空けて 3 回まで試す
    #[tokio::test]
    async fn st30_place_returned_drive_is_tried_three_times() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
        server.run_until("2026-11-30T09:59:00").await;
        site.tool_file("mode", "copy-fail");
        plug(&site, "keep");
        let into_chosen = format!("-D {}/", chosen.display());
        let count = || {
            site.calls("pg_basebackup")
                .iter()
                .filter(|call| call.contains(&into_chosen))
                .count()
        };

        let mut attempts: Vec<DateTime<Utc>> = Vec::new();
        let mut now = jst("2026-11-30T09:59:00");
        while now < jst("2026-11-30T23:59:00") {
            now += TimeDelta::minutes(1);
            server.tick(now).await;
            if count() > attempts.len() {
                attempts.push(now);
            }
        }

        assert_eq!(count(), 3, "{attempts:?}");
        assert_eq!(attempts.len(), 3);
        assert!(attempts
            .windows(2)
            .all(|pair| pair[1] - pair[0] >= TimeDelta::hours(1)));
        assert!(taken_in(&chosen).is_empty());
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
    }

    // code.md R12: その日の上限まで失敗した後は、選んだ置き場に試しのファイルを毎分は書かない（1 時間に 1 回まで）
    #[tokio::test]
    async fn st30_place_daily_limit_does_not_write_test_every_minute() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        site.tool_file("mode", "copy-fail");
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        server.run_until("2026-11-30T04:00:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        // 試しのファイルを書く前に、前の残りを消す。置いた残りが消えたら試した
        let leftover = chosen.join("write-test.tmp");
        let mut tests = 0;
        let mut now = jst("2026-11-30T04:00:00");
        while now < jst("2026-11-30T23:59:00") {
            fs::write(&leftover, b"left").unwrap();
            now += TimeDelta::minutes(1);
            server.tick(now).await;
            if !leftover.exists() {
                tests += 1;
            }
        }

        assert!(tests <= 20, "試しのファイルを {tests} 回書いた");
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        assert!(taken_in(&site.sets_dir()).is_empty());
    }

    /// 置き場の組と状態の記録を消す。目録を読み直せば、今日の組が無いように見える。
    fn forget_the_set_of_the_day(site: &Site) {
        for set in taken_in(&site.sets_dir()) {
            fs::remove_dir_all(site.sets_dir().join(set.name.as_str())).unwrap();
        }
        fs::remove_file(site.config().status_file()).unwrap();
    }

    // code.md R24: 既定の置き場に取った日に、戻った選んだ置き場がその日の上限まで失敗した後は、目録を読み直さない
    // （起き直した後は、1 回読んで今日の組があると分かったら読まない）
    async fn limit_after_a_default_set(restarted: bool) {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        server.run_until("2026-11-30T02:05:00").await;
        site.tool_file("mode", "copy-fail");
        plug(&site, "keep");
        server.run_until("2026-11-30T06:00:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 4);
        if restarted {
            drop(server);
            server = Server::boot(&site, "2026-11-30T06:30:00").await;
            server.run_until("2026-11-30T06:45:00").await;
        }
        forget_the_set_of_the_day(&site);
        // 読み直せば既定の置き場に取る判定になり、試しのファイルを書く（前の残りを消す）
        let leftover = chosen.join("write-test.tmp");
        fs::write(&leftover, b"left").unwrap();
        server.run_until("2026-11-30T12:00:00").await;

        assert!(
            leftover.exists(),
            "目録を読み直した（起き直し: {restarted}）"
        );
        assert_eq!(site.calls("pg_basebackup").len(), 4);
    }

    #[tokio::test]
    async fn st30_place_daily_limit_after_a_default_set_does_not_read_the_sets_again() {
        limit_after_a_default_set(false).await;
    }

    #[tokio::test]
    async fn st30_place_daily_limit_after_a_restart_does_not_read_the_sets_again() {
        limit_after_a_default_set(true).await;
    }

    // code.md R24: 既定の置き場に取った日に、選んだ置き場が書けないままなら目録を読み直さない。書けるようになれば取る
    #[tokio::test]
    async fn st30_place_unwritable_chosen_place_does_not_read_the_sets_again() {
        use std::os::unix::fs::PermissionsExt as _;
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let lock = |mode| {
            fs::set_permissions(&chosen, fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o500);
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
        server.run_until("2026-11-30T02:05:00").await;
        forget_the_set_of_the_day(&site);
        // 読み直せば既定の置き場に取りにいく
        server.run_until("2026-11-30T09:00:00").await;
        lock(0o700);
        assert_eq!(site.calls("pg_basebackup").len(), 1);

        server.run_until("2026-11-30T09:02:00").await;
        assert_eq!(taken_in(&chosen).len(), 1);
    }

    /// 置き場に、目録が名前付きパイプの組を置く。目録を読もうとした回数を数える。
    struct ReadCounter {
        manifest: PathBuf,
        reads: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl ReadCounter {
        fn new(sets_dir: &Path) -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            let name = SetName::new(jst("2026-11-29T02:00:00"), SetKind::Full);
            let folder = sets_dir.join(name.as_str());
            fs::create_dir_all(&folder).unwrap();
            let manifest = folder.join("manifest.json");
            let made = std::process::Command::new("mkfifo").arg(&manifest).status();
            assert!(made.unwrap().success());
            let reads = Arc::new(AtomicUsize::new(0));
            let (pipe, count) = (manifest.clone(), reads.clone());
            // 書き手として開くと、読み手が開くまで待つ。パイプが消えたら終わる
            std::thread::spawn(move || {
                while let Ok(writer) = fs::OpenOptions::new().write(true).open(&pipe) {
                    count.fetch_add(1, Ordering::SeqCst);
                    drop(writer);
                    // 同じ読み手をもう一度数えないように、閉じるのを待つ
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            });
            Self { manifest, reads }
        }

        fn reads(&self) -> usize {
            self.reads.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    impl Drop for ReadCounter {
        fn drop(&mut self) {
            // 待っている書き手を放してから消す
            let reader = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.manifest);
            let _ = fs::remove_file(&self.manifest);
            drop(reader);
        }
    }

    /// 選んだ置き場が書けず、既定の置き場の回が失敗して、次の試しを待つ間に目録を読まない。
    async fn unwritable_and_default_waits(from: &str, until: &str, attempts: usize) {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        site.tool_file("mode", "copy-fail");
        let _denied = ReadOnly::new(chosen);
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        server.run_until(from).await;
        assert_eq!(site.calls("pg_basebackup").len(), attempts);
        let counter = ReadCounter::new(&site.sets_dir());
        // 数えられる組の名前で、読めば数が増える
        assert_eq!(scan_sets(&site.sets_dir()).unwrap().unreadable.len(), 1);
        let before = counter.reads();
        assert!(before > 0);

        server.run_until(until).await;

        assert_eq!(counter.reads(), before, "目録を読み直した");
        assert_eq!(site.calls("pg_basebackup").len(), attempts);
    }

    // code.md R24: 選んだ置き場が書けず、既定の置き場がその日の上限の間は、目録を読まない
    #[tokio::test]
    async fn st30_place_unwritable_with_the_default_limit_does_not_read_the_sets_again() {
        unwritable_and_default_waits("2026-11-30T04:30:00", "2026-11-30T12:00:00", 3).await;
    }

    // code.md R24: 選んだ置き場が書けず、既定の置き場の失敗の後の間は、目録を読まない
    #[tokio::test]
    async fn st30_place_unwritable_with_the_default_retry_wait_does_not_read_the_sets_again() {
        unwritable_and_default_waits("2026-11-30T02:05:00", "2026-11-30T02:55:00", 1).await;
    }

    // code.md R12・R24: 既定の置き場が上限の間、書けなかった選んだ置き場を試すのは 1 時間に 1 回。書けるようになれば取る
    #[tokio::test]
    async fn st30_place_unwritable_with_the_default_limit_is_tried_every_hour() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        site.tool_file("mode", "copy-fail");
        let denied = ReadOnly::new(chosen.clone());
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        server.run_until("2026-11-30T06:10:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);
        drop(denied);
        site.tool_file("mode", "");
        server.run_until("2026-11-30T06:50:00").await;
        assert_eq!(site.calls("pg_basebackup").len(), 3);

        server.run_until("2026-11-30T07:10:00").await;
        assert_eq!(taken_in(&chosen).len(), 1);
        assert!(taken_in(&site.sets_dir()).is_empty());
    }

    // code.md R24: 書けなかった選んだ置き場を外して挿し直したら、すぐに書けるかを見直す
    #[tokio::test]
    async fn st30_place_unwritable_then_replugged_is_tried_at_once() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        site.tool_file("mode", "copy-fail");
        let denied = ReadOnly::new(chosen.clone());
        let _hold = freeze();
        let mut server = through_two_oclock(&site, "2026-11-30").await;
        server.run_until("2026-11-30T06:10:00").await;
        drop(denied);
        site.tool_file("mode", "");
        unplug(&site, "keep");
        server.run_until("2026-11-30T06:15:00").await;
        plug(&site, "keep");
        server.run_until("2026-11-30T06:17:00").await;

        assert_eq!(taken_in(&chosen).len(), 1);
        assert!(taken_in(&site.sets_dir()).is_empty());
    }

    /// `from` の 2:00 から `days` 日、毎日 1 回ずつ（日曜は完全で）取る。
    async fn rounds_for(site: &Site, from: NaiveDate, days: u64) {
        use chrono::{Datelike as _, Weekday};
        let mut date = from;
        for _ in 0..days {
            let kind = if date.weekday() == Weekday::Sun {
                SetKind::Full
            } else {
                SetKind::Incremental
            };
            round_at(site, at_two(date), kind).await.unwrap();
            date = date.succ_opt().unwrap();
        }
    }

    // Scenario: 同じフォルダを選び直す前の組は、保持で消えない
    #[tokio::test]
    async fn st30_place_sets_of_an_older_mark_survive_reselection() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        rounds_for(&site, day("2026-11-30"), 2).await;
        let old = names_in(&chosen);
        assert_eq!(old.len(), 2);
        choose(&site, "other", SECOND);
        rounds_for(&site, day("2026-12-02"), 1).await;
        choose(&site, "keep", THIRD);

        let first_after = round_at(&site, at_two(day("2026-12-03")), SetKind::Incremental)
            .await
            .unwrap();
        rounds_for(&site, day("2026-12-04"), 39).await;

        assert_eq!(first_after.manifest.kind, SetKind::Full);
        assert_present(&chosen, &old);
        // 今の印の鎖には保持が当たっている
        assert!(!chosen.join(first_after.name.as_str()).exists());
    }

    // Scenario: 選び直した後も、前に選んでいた置き場の組は残る
    #[tokio::test]
    async fn st30_place_previous_chosen_place_is_left_alone() {
        let site = Site::new().await;
        let previous = choose(&site, "keep", FIRST);
        rounds_for(&site, day("2026-11-30"), 3).await;
        let old = names_in(&previous);
        assert_eq!(old.len(), 3);
        choose(&site, "other", SECOND);
        let before = snapshot(&folder(&site, "keep"));

        rounds_for(&site, day("2026-12-03"), 40).await;

        assert_present(&previous, &old);
        assert_eq!(snapshot(&folder(&site, "keep")), before);
    }

    // Scenario: 選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る
    #[tokio::test]
    async fn st30_place_returning_round_builds_on_the_chosen_chain() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let monday = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        unplug(&site, "keep");
        let tuesday = round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();
        assert_eq!(tuesday.manifest.kind, SetKind::Full);
        plug(&site, "keep");

        let wednesday = round_at(&site, jst("2026-12-02T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(wednesday.manifest.kind, SetKind::Incremental);
        assert_eq!(
            wednesday.manifest.depends_on.as_deref(),
            Some(monday.name.as_str())
        );
        assert_eq!(
            names_in(&chosen),
            [monday.name.as_str(), wednesday.name.as_str()]
        );
        let parent = chosen
            .join(monday.name.as_str())
            .join("db")
            .join("backup_manifest");
        let last = site.calls("pg_basebackup").pop().unwrap();
        assert!(
            last.contains(&format!("--incremental={}", parent.display())),
            "{last}"
        );
    }

    // Scenario: 選んだ置き場に取れた後は、最後に取れた組の置き場が chosen になる
    #[tokio::test]
    async fn st30_place_status_names_the_chosen_place() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        let status = status_of(&site).await;

        assert_eq!(status["last_success"]["place"], "chosen");
        assert_eq!(status["chosen_unavailable"], Value::Null);
        assert_eq!(status["sets"]["count"], 1);
    }

    // Scenario: 今の印を持たない組は、状態の組の数に数えない
    #[tokio::test]
    async fn st30_place_status_counts_only_the_current_mark() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", SECOND);
        let today = day("2026-12-04");
        lay_daily(&chosen, FIRST, 1, before(today, 3), before(today, 2));
        lay_daily(&chosen, SECOND, 3, before(today, 1), before(today, 1));
        assert_eq!(names_in(&chosen).len(), 3);

        assert_eq!(status_of(&site).await["sets"]["count"], 1);
    }

    // Scenario: 置き場を選んでいなければ、届かなかった回の欄は空
    #[tokio::test]
    async fn st30_place_status_without_a_choice_has_no_unreachable_round() {
        let site = Site::new().await;
        // 前に選んでいたときの記録が残っていても、選んでいなければ空
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        round_at(&site, jst("2026-11-29T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        *site.chosen.lock().unwrap() = None;

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();

        let status = status_of(&site).await;
        assert_eq!(status["last_success"]["place"], "default");
        assert_eq!(status["chosen_unavailable"], Value::Null);
    }

    // Scenario: 選んだ置き場が読めない回の組の数は、既定の置き場の分だけ
    #[tokio::test]
    async fn st30_place_status_counts_the_default_place_when_unreadable() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let today = day("2026-12-04");
        lay_daily(
            &site.sets_dir(),
            "default",
            1,
            before(today, 2),
            before(today, 1),
        );
        lay_daily(&chosen, FIRST, 3, before(today, 3), before(today, 1));
        assert_eq!(status_of(&site).await["sets"]["count"], 5);

        unplug(&site, "keep");

        assert_eq!(status_of(&site).await["sets"]["count"], 2);
    }

    // Scenario: 選んだ置き場の印が合わなければ、そこに書かない
    #[tokio::test]
    async fn st30_place_wrong_mark_is_never_written() {
        for mark in [None, Some(SECOND)] {
            let site = Site::new().await;
            let chosen = choose(&site, "keep", FIRST);
            fs::remove_file(chosen.join("place.json")).unwrap();
            if let Some(other) = mark {
                put(
                    &chosen,
                    "place.json",
                    json!({ "id": other }).to_string().as_bytes(),
                );
            }
            let before = snapshot(&folder(&site, "keep"));

            round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
                .await
                .unwrap();

            assert_eq!(snapshot(&folder(&site, "keep")), before, "{mark:?}");
            assert_eq!(taken_in(&site.sets_dir()).len(), 1, "{mark:?}");
        }
    }

    #[tokio::test]
    async fn st30_place_folder_without_a_mark_gets_nothing_created() {
        let site = Site::new().await;
        fs::create_dir_all(folder(&site, "keep")).unwrap();
        *site.chosen.lock().unwrap() = Some((folder(&site, "keep"), FIRST.to_owned()));
        let _hold = freeze();

        let _server = through_two_oclock(&site, "2026-11-30").await;

        assert!(snapshot(&folder(&site, "keep")).is_empty());
        assert_eq!(taken_in(&site.sets_dir()).len(), 1);
    }

    #[tokio::test]
    async fn st30_place_status_record_stays_in_the_state_place() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);

        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();

        assert!(site.path("state/backups/status.json").is_file());
        let outside = snapshot(&folder(&site, "keep"));
        assert!(!outside.is_empty());
        assert!(
            outside.iter().all(|(path, _)| !path
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("status")),
            "状態の記録が組の置き場にある"
        );
    }

    // Scenario: 置き場を替えた後の最初の回は完全を取る
    #[tokio::test]
    async fn st30_place_first_round_after_a_change_is_full() {
        let site = Site::new().await;
        // 月曜〜水曜は既定の置き場
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        rounds_for(&site, day("2026-12-01"), 2).await;
        let chosen = choose(&site, "keep", FIRST);
        let _hold = freeze();

        let _server = through_two_oclock(&site, "2026-12-03").await;

        let taken = taken_in(&chosen);
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].manifest.kind, SetKind::Full);
        assert_eq!(taken[0].manifest.depends_on, None);
    }

    // Scenario: 保持は 2 つの置き場のそれぞれに当たる
    #[tokio::test]
    async fn st30_place_retention_applies_to_each_place() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let today = day("2026-12-04"); // 金曜。33 日前は日曜
        let old = lay_daily(
            &site.sets_dir(),
            "default",
            1,
            before(today, 40),
            before(today, 10),
        );
        // 選んだ置き場にも期限の切れた鎖がある（code.md R38）
        let expired = lay_daily(&chosen, FIRST, 50, before(today, 50), before(today, 48));
        let new = lay_daily(&chosen, FIRST, 100, before(today, 9), before(today, 1));
        // 記録が無いと、組の時刻の間から時計の飛びを数え直して古い鎖を残す
        let record = json!({ "last_attempt": at_two(before(today, 1)) });
        put(
            &site.path("state/backups"),
            "status.json",
            record.to_string().as_bytes(),
        );
        site.remember(&chosen);

        round_at(&site, at_two(today), SetKind::Incremental)
            .await
            .unwrap();

        assert_absent(&site.sets_dir(), &names(&old, |d| d < before(today, 33)));
        assert_present(&site.sets_dir(), &names(&old, |d| d >= before(today, 33)));
        assert_absent(&chosen, &names(&expired, |_| true));
        assert_present(&chosen, &names(&new, |_| true));
    }

    // Scenario: 選んだ置き場に新しい鎖があれば、既定の置き場の最後の鎖も期間を過ぎて消える
    #[tokio::test]
    async fn st30_place_newer_chosen_chain_releases_the_last_default_chain() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let today = day("2026-12-04");
        let old = lay_daily(
            &site.sets_dir(),
            "default",
            1,
            before(today, 55),
            before(today, 41),
        );
        let new = lay_daily(&chosen, FIRST, 100, before(today, 39), before(today, 1));
        site.remember(&chosen);

        round_at(&site, at_two(today), SetKind::Incremental)
            .await
            .unwrap();

        assert_absent(&site.sets_dir(), &names(&old, |_| true));
        // 最新の鎖（直近の日曜から）は残っている
        assert_present(&chosen, &names(&new, |d| d >= before(today, 5)));
    }

    // Scenario: 選んだ置き場が読めない回は、既定の置き場の最後の鎖を消さない
    #[tokio::test]
    async fn st30_place_unreadable_chosen_place_keeps_the_last_default_chain() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        unplug(&site, "keep");
        let today = day("2026-12-04");
        // 55・48・41 日前より後ろの日曜で鎖が分かれる。どれも 40 日より前
        let old = lay_daily(
            &site.sets_dir(),
            "default",
            1,
            before(today, 55),
            before(today, 41),
        );
        // 昨日まで選んだ置き場に取れていた（時計の守りで見送らないように）
        let yesterday = at_two(before(today, 1));
        let record = json!({
            "last_attempt": yesterday,
            "last_success": {
                "name": SetName::new(yesterday, SetKind::Incremental).as_str(),
                "seq": 100,
                "kind": SetKind::Incremental,
                "at": yesterday,
                "place": FIRST,
            }
        });
        put(
            &site.path("state/backups"),
            "status.json",
            record.to_string().as_bytes(),
        );
        fill_drive(&site);

        let result = round_at(&site, at_two(today), SetKind::Incremental).await;

        assert_eq!(result.unwrap_err(), FailureReason::NoSpace);
        let last_sunday = before(today, 47); // 10/18（日）
        assert_present(&site.sets_dir(), &names(&old, |d| d >= last_sunday));
        assert_absent(&site.sets_dir(), &names(&old, |d| d < last_sunday));
    }

    // Scenario: 正式版と開発版が同じフォルダを選んでも、組は分かれる
    #[tokio::test]
    async fn st30_place_channels_sharing_a_folder_stay_apart() {
        let site = Site::new().await;
        let official = sets_under(&site, "keep");
        let dev = folder(&site, "keep").join("ashiato-backups/sets-dev");
        for (channel, dir, id, at) in [
            (Channel::Official, &official, FIRST, "2026-11-30T02:00:00"),
            (Channel::Dev, &dev, SECOND, "2026-11-30T02:30:00"),
        ] {
            put(
                dir,
                "place.json",
                json!({ "id": id }).to_string().as_bytes(),
            );
            *site.chosen.lock().unwrap() = Some((folder(&site, "keep"), id.to_owned()));
            *site.now.lock().unwrap() = jst(at);
            let config = site.config_for(channel, &site.settings());
            run_once(&site.pool, &config, SetKind::Full, &site.clock())
                .await
                .unwrap();
        }

        assert_eq!(names_in(&official), ["20261129T170000Z-full"]);
        assert_eq!(names_in(&dev), ["20261129T173000Z-full"]);
        assert!(taken_in(&site.sets_dir()).is_empty());
        assert!(taken_in(&site.path("state/backups/sets-dev")).is_empty());
    }

    // 空きは組を書く置き場のドライブで確かめる（D22（仮））
    #[tokio::test]
    async fn st30_place_room_is_measured_where_the_set_is_written() {
        let site = Site::new().await;
        let chosen = choose(&site, "keep", FIRST);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut config = site.config();
        let log = asked.clone();
        config.space = Arc::new(move |path: &Path| {
            log.lock().unwrap().push(path.to_path_buf());
            Some(DriveSpace {
                total: 1000 * GIB,
                free: 900 * GIB,
            })
        });
        *site.now.lock().unwrap() = jst("2026-11-30T02:00:00");

        run_once(&site.pool, &config, SetKind::Full, &site.clock())
            .await
            .unwrap();

        assert_eq!(*asked.lock().unwrap(), [chosen]);
    }

    // 戻した後の最初の回が既定の置き場に取れても、選んだ置き場の戻す前の鎖には積まない（D11）
    #[tokio::test]
    async fn st30_place_restored_database_never_builds_on_an_older_chain() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        unplug(&site, "keep");
        put(&site.path("state/backups"), "restored", b"");
        round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();
        plug(&site, "keep");

        let back = round_at(&site, jst("2026-12-02T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(back.manifest.kind, SetKind::Full);
        assert_eq!(
            round_at(&site, jst("2026-12-03T02:00:00"), SetKind::Incremental)
                .await
                .unwrap()
                .manifest
                .kind,
            SetKind::Incremental
        );
    }

    // code.md R35: 戻した後の最初の回の記録を書けなければ、戻した印を残す（次の回も完全になる）
    #[tokio::test]
    async fn st30_place_restored_mark_stays_until_the_record_is_written() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        unplug(&site, "keep");
        let mark = site.path("state/backups/restored");
        put(&site.path("state/backups"), "restored", b"");
        // 記録の書きかけの名前をフォルダで塞ぐ
        let blocked = site.path("state/backups/status.json.tmp");
        fs::create_dir(&blocked).unwrap();
        round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();
        assert!(mark.exists(), "記録を書けなかったのに戻した印を消した");
        fs::remove_dir(&blocked).unwrap();
        plug(&site, "keep");

        let back = round_at(&site, jst("2026-12-02T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(back.manifest.kind, SetKind::Full);
        assert_eq!(back.manifest.place, FIRST);
        assert!(!mark.exists());
    }

    /// 選んだ置き場に完全 → 外す → 戻した印 → 既定の置き場の回（印が消える）まで。
    async fn restored_while_unplugged() -> Site {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        unplug(&site, "keep");
        put(&site.path("state/backups"), "restored", b"");
        round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();
        assert!(!site.path("state/backups/restored").exists());
        site
    }

    async fn kind_at(site: &Site, time: &str) -> SetKind {
        let set = round_at(site, jst(time), SetKind::Incremental).await;
        set.unwrap().manifest.kind
    }

    // code.md R43: 戻した後に記録を失っても、選んだ置き場の戻す前の鎖には積まない
    #[tokio::test]
    async fn st30_place_lost_record_never_builds_on_an_older_chain() {
        let site = restored_while_unplugged().await;
        fs::remove_file(site.config().status_file()).unwrap();
        plug(&site, "keep");

        assert_eq!(kind_at(&site, "2026-12-02T02:00:00").await, SetKind::Full);
        assert_eq!(
            kind_at(&site, "2026-12-03T02:00:00").await,
            SetKind::Incremental
        );
    }

    // code.md R43: 記録が無い・壊れた・中身の空の後に、既定の置き場の回をはさんでも同じ
    #[tokio::test]
    async fn st30_place_lost_record_is_not_settled_by_the_other_place() {
        for broken in [None, Some("{"), Some("{}")] {
            let site = restored_while_unplugged().await;
            let record = site.config().status_file();
            match broken {
                None => fs::remove_file(record).unwrap(),
                Some(body) => fs::write(record, body).unwrap(),
            }
            assert_eq!(kind_at(&site, "2026-12-02T02:00:00").await, SetKind::Full);
            assert_eq!(
                kind_at(&site, "2026-12-03T02:00:00").await,
                SetKind::Incremental
            );
            plug(&site, "keep");

            let back = round_at(&site, jst("2026-12-04T02:00:00"), SetKind::Incremental)
                .await
                .unwrap();

            assert_eq!(back.manifest.kind, SetKind::Full, "{broken:?}");
            assert_eq!(back.manifest.place, FIRST);
            assert_eq!(
                kind_at(&site, "2026-12-05T02:00:00").await,
                SetKind::Incremental
            );
        }
    }

    // code.md R43: 記録を失った後に戻しても、番号の大きい戻す前の鎖には積まない
    #[tokio::test]
    async fn st30_place_lost_record_before_a_restore_is_safe_too() {
        let site = Site::new().await;
        choose(&site, "keep", FIRST);
        for day in ["2026-11-28", "2026-11-29", "2026-11-30"] {
            round_at(&site, jst(&format!("{day}T02:00:00")), SetKind::Full)
                .await
                .unwrap();
        }
        unplug(&site, "keep");
        fs::remove_file(site.config().status_file()).unwrap();
        put(&site.path("state/backups"), "restored", b"");
        let restored = round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental)
            .await
            .unwrap();
        assert_eq!(restored.manifest.seq, 1);
        plug(&site, "keep");

        assert_eq!(kind_at(&site, "2026-12-02T02:00:00").await, SetKind::Full);
    }

    /// 選んだ置き場を、印の無い空の `ashiato-backups/sets` に替える（別の外付け・ほかの利用者）。
    fn swap(site: &Site) {
        unplug(site, "keep");
        fs::create_dir_all(sets_under(site, "keep")).unwrap();
    }

    /// 試験の差し込みで、原本の段の手前で `change` を 1 回はさんで選んだ置き場に取る。
    async fn changed_before_the_files(
        site: &Site,
        change: impl FnOnce(&Path),
    ) -> Result<CompletedSet, FailureReason> {
        let pause = site.path("pause");
        let mut settings = site.settings();
        settings.insert(
            "ASHIATO_SERVER_TEST_BACKUP_PAUSE".to_owned(),
            pause.display().to_string(),
        );
        let config = site.config_for(Channel::Official, &settings);
        *site.now.lock().unwrap() = jst("2026-11-30T02:00:00");
        let (pool, clock) = (site.pool.clone(), site.clock());
        let round =
            tokio::spawn(async move { run_once(&pool, &config, SetKind::Full, &clock).await });
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while !pause.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("組を書く途中で止まらない");
        let written: PathBuf =
            serde_json::from_slice(&fs::read(site.path("state/backups/writing.json")).unwrap())
                .unwrap();
        change(&written);
        fs::remove_file(pause).unwrap();
        round.await.unwrap()
    }

    // code.md R34: 印を見た後に置き場が替わっても、印の無い方には書かない。次の回は既定の置き場に取る
    #[tokio::test]
    async fn st30_place_swapped_before_the_copy_is_never_written() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        choose(&site, "keep", FIRST);
        let mut config = site.config();
        let space = DriveSpace {
            total: 1000 * GIB,
            free: 900 * GIB,
        };
        let real = folder(&site, "keep");
        let (away, sets) = (site.path("unplugged"), sets_under(&site, "keep"));
        config.space = Arc::new(move |_: &Path| {
            fs::rename(&real, &away).unwrap();
            fs::create_dir_all(&sets).unwrap();
            Some(space)
        });
        *site.now.lock().unwrap() = jst("2026-11-30T02:00:00");

        let result = run_once(&site.pool, &config, SetKind::Full, &site.clock()).await;

        assert_eq!(result.unwrap_err(), FailureReason::DbCopyFailed);
        assert!(names_in(&sets_under(&site, "keep")).is_empty());
        assert_eq!(snapshot(&sets_under(&site, "keep")), []);
        assert_eq!(site.calls("pg_basebackup").len(), 0, "DB を写し始めた");

        let next = round_at(&site, jst("2026-11-30T03:00:00"), SetKind::Full)
            .await
            .unwrap();
        assert_eq!(next.manifest.place, "default");
        assert_eq!(snapshot(&sets_under(&site, "keep")), []);
    }

    // code.md R34: DB を写している間に替わったら、替わった方に書けた写しを残さない
    #[tokio::test]
    async fn st30_place_swapped_during_the_copy_leaves_nothing_behind() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        choose(&site, "keep", FIRST);

        let result = changed_before_the_files(&site, |written| {
            swap(&site);
            // 替わった後に、道具が写しの残りを書いた形
            put(written, "db/base", b"db");
        })
        .await;

        assert_eq!(result.unwrap_err(), FailureReason::MediaCopyFailed);
        assert_eq!(snapshot(&sets_under(&site, "keep")), []);
    }

    // code.md R34: 原本を写している間に替わったら、替わった方で組を終えない
    #[tokio::test]
    async fn st30_place_swapped_during_the_files_is_never_finished() {
        let site = Site::new().await;
        let at = PlaceAt {
            place: Place::Chosen,
            dir: choose(&site, "keep", FIRST),
            mark: FIRST.to_owned(),
        };
        let set = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        let name = SetName::new(jst("2026-12-01T02:00:00"), SetKind::Full);
        let part = at.dir.join(format!("{}.part", name.as_str()));
        swap(&site);
        // 原本の段は、替わった方にもフォルダを作って書く
        put(&part, "media/a.jpg", b"a");

        finish(&at, &part, &name, &set.manifest, None).unwrap_err();

        assert!(names_in(&at.dir).is_empty());
    }

    // code.md R36: 目録が一度「無い」と読めただけの取れた組は、消さない
    #[tokio::test]
    async fn st30_place_set_seen_once_without_its_manifest_is_not_removed() {
        let site = Site::new().await;
        let dir = choose(&site, "keep", FIRST);
        let set = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        let taken = dir.join(set.name.as_str());
        let broken = dir.join("20260101T000000Z-full");
        put(&broken, "db/x", b"x");
        let at = |place| PlaceAt {
            place,
            dir: dir.clone(),
            mark: FIRST.to_owned(),
        };
        let leftovers = [taken.clone(), broken.clone()];

        // 印が読めない間は、どれも消さない
        fs::rename(dir.join("place.json"), dir.join("aside")).unwrap();
        clean_leftovers(&at(Place::Chosen), &leftovers, None).unwrap_err();
        assert!(broken.exists());
        fs::rename(dir.join("aside"), dir.join("place.json")).unwrap();

        clean_leftovers(&at(Place::Chosen), &leftovers, None).unwrap();
        assert!(taken.join("manifest.json").is_file(), "取れた組を消した");
        assert!(!broken.exists());

        put(&broken, "db/x", b"x");
        clean_leftovers(&at(Place::Default), &leftovers, None).unwrap();
        assert!(taken.join("manifest.json").is_file(), "取れた組を消した");
        assert!(!broken.exists());
    }

    // code.md R34: 印が別の置き場のリンク越しに読めるだけの置き場には書かない
    #[tokio::test]
    async fn st30_place_mark_behind_a_link_is_unreachable() {
        for link_folder in [true, false] {
            let site = Site::new().await;
            choose(&site, "keep", FIRST);
            unplug(&site, "keep");
            let real = site.path("unplugged/ashiato-backups/sets");
            if link_folder {
                std::os::unix::fs::symlink(site.path("unplugged"), folder(&site, "keep")).unwrap();
            } else {
                fs::create_dir_all(sets_under(&site, "keep")).unwrap();
                std::os::unix::fs::symlink(
                    real.join("place.json"),
                    sets_under(&site, "keep").join("place.json"),
                )
                .unwrap();
            }

            let set = round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
                .await
                .unwrap();

            assert_eq!(set.manifest.place, "default", "{link_folder}");
            assert!(taken_in(&real).is_empty(), "{link_folder}");
        }
    }

    // 置き場を替えた直後でも、原本の置き場が見えなくなっていれば「空」として取らない（D40（仮））
    #[tokio::test]
    async fn st30_place_missing_originals_are_noticed_after_a_change() {
        let site = Site::new().await;
        put(&site.path("state/media"), "a.jpg", b"a");
        round_at(&site, jst("2026-11-30T02:00:00"), SetKind::Full)
            .await
            .unwrap();
        choose(&site, "keep", FIRST);
        fs::remove_dir_all(site.path("state/media")).unwrap();

        let result = round_at(&site, jst("2026-12-01T02:00:00"), SetKind::Incremental).await;

        assert_eq!(result.unwrap_err(), FailureReason::MediaCopyFailed);
    }

    /// `date` の 2:00 の回。日曜は完全、ほかは増分。
    async fn round_on(site: &Site, date: NaiveDate) -> Result<CompletedSet, FailureReason> {
        use chrono::{Datelike as _, Weekday};
        let kind = if date.weekday() == Weekday::Sun {
            SetKind::Full
        } else {
            SetKind::Incremental
        };
        round_at(site, at_two(date), kind).await
    }

    // Scenario: 選んだ置き場が読めない間に時計が先へ進んでも、選んだ置き場の進む前の組は残る
    #[tokio::test]
    async fn st30_ahead_unreadable_chosen_place_keeps_its_earlier_sets() {
        let site = Site::new().await;
        let sets = choose(&site, "E", FIRST);
        let today = day("2026-12-04");
        // 30 日前の日（11/4）を含む鎖は 11/1（日）から
        lay_daily(&sets, FIRST, 1, day("2026-11-01"), before(today, 1));
        round_on(&site, today).await.unwrap();
        let earlier = names_in(&sets);
        unplug(&site, "E");
        let jumped = today.checked_add_days(Days::new(40)).unwrap();
        round_at(&site, at_two(jumped), SetKind::Full)
            .await
            .unwrap();
        plug(&site, "E");

        let next = round_on(&site, jumped.succ_opt().unwrap()).await.unwrap();

        assert_eq!(next.manifest.place, FIRST);
        assert_present(&sets, &earlier);
    }

    // 記録を失った回に読めなかった置き場は、読めた回に組の時刻から数え直す
    #[tokio::test]
    async fn st30_ahead_lost_record_recounts_the_chosen_place_when_it_returns() {
        let site = Site::new().await;
        let sets = choose(&site, "E", FIRST);
        let today = day("2026-12-04");
        let laid = lay_daily(&sets, FIRST, 1, day("2026-11-01"), before(today, 1));
        // 時計が 40 日先へ進んだ回の組。状態の記録は無い
        let jumped = today.checked_add_days(Days::new(40)).unwrap();
        lay_daily(&sets, FIRST, 100, jumped, jumped);
        unplug(&site, "E");
        round_at(&site, at_two(jumped.succ_opt().unwrap()), SetKind::Full)
            .await
            .unwrap();
        plug(&site, "E");

        let back = jumped.checked_add_days(Days::new(2)).unwrap();
        let next = round_on(&site, back).await.unwrap();

        assert_eq!(next.manifest.place, FIRST);
        assert_present(&sets, &names(&laid, |_| true));
    }

    // Scenario: 届かない回が既定の置き場で 3 日続けて失敗した後も、選んだ置き場に取れた回は 30 日より古い鎖を消す
    #[tokio::test]
    async fn st30_ahead_failures_while_unreachable_do_not_stop_the_chosen_retention() {
        let site = Site::new().await;
        let sets = choose(&site, "E", FIRST);
        let friday = day("2026-12-04");
        // 最も古い鎖は 11/1（日）から 11/7（土）まで。4 日後の下限 11/8 で期間を過ぎる
        let laid = lay_daily(&sets, FIRST, 1, day("2026-11-01"), before(friday, 1));
        round_on(&site, friday).await.unwrap();
        let oldest = names(&laid, |d| d <= day("2026-11-07"));
        unplug(&site, "E");
        fill_drive(&site);
        for offset in 1..=3 {
            let date = friday.checked_add_days(Days::new(offset)).unwrap();
            assert_eq!(
                round_on(&site, date).await.unwrap_err(),
                FailureReason::NoSpace
            );
        }
        plug(&site, "E");
        *site.space.lock().unwrap() = DriveSpace {
            total: 1000 * GIB,
            free: 900 * GIB,
        };
        assert_present(&sets, &oldest);

        let back = friday.checked_add_days(Days::new(4)).unwrap();
        round_on(&site, back).await.unwrap();

        assert_absent(&sets, &oldest);
    }

    // code.md R22: 選んだ置き場に書く回は、既定の置き場の書きかけも片付ける
    #[tokio::test]
    async fn st30_place_leftover_in_the_default_place_is_removed_by_chosen_rounds() {
        let site = Site::new().await;
        let left = site.sets_dir().join("20261129T000000Z-full.part");
        put(&left, "db/base", b"db");
        put(&left, "media/a.jpg", b"a");
        site.record_writing(&left);
        let no_manifest = site.sets_dir().join("20261128T000000Z-full");
        put(&no_manifest, "db/base", b"db");
        put(&site.sets_dir(), "memo/keep.txt", b"k");
        let chosen = choose(&site, "keep", FIRST);

        round_on(&site, day("2026-11-30")).await.unwrap();

        assert_eq!(taken_in(&chosen).len(), 1);
        assert_eq!(site.folders(), ["memo"]);
    }

    // code.md R15: 記録を失い、読めなかった選んだ置き場が戻った回がちょうど 2 回目の飛びでも、残している件を数え直す
    #[tokio::test]
    async fn st30_ahead_second_jump_on_the_returning_round_keeps_the_earlier_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let plus = |date: NaiveDate, days| date.checked_add_days(Days::new(days)).unwrap();
        lay_daily(
            &site.sets_dir(),
            "default",
            1,
            day("2026-11-01"),
            before(today, 1),
        );
        round_on(&site, today).await.unwrap();
        let earlier = names_in(&site.sets_dir());
        assert!(earlier.len() > 30, "{earlier:?}");
        // 1 回目の飛び（既定の置き場）→ 選んだ置き場に 10 回
        let jumped = plus(today, 40);
        round_on(&site, jumped).await.unwrap();
        choose(&site, "E", FIRST);
        rounds_for(&site, plus(jumped, 1), 10).await;
        // 記録を失い、外付けを外した回
        unplug(&site, "E");
        fs::remove_file(site.config().status_file()).unwrap();
        round_at(&site, at_two(plus(jumped, 11)), SetKind::Full)
            .await
            .unwrap();
        // 外付けが戻った回が 2 回目の飛び
        plug(&site, "E");
        let second = plus(jumped, 11 + 40);
        round_at(&site, at_two(second), SetKind::Full)
            .await
            .unwrap();
        let first_jump = site.status().clock_jumps[0].clone();
        assert_eq!(first_jump.at, at_two(jumped));
        // 飛んだ間は 1 日とだけ数える: 数え直した既定の置き場の 11 日空き（10 日ずらす）と、2 回目の飛びの 40 日（39 日）
        assert_eq!(first_jump.counting_from, at_two(plus(jumped, 10 + 39)));

        round_on(&site, plus(second, 1)).await.unwrap();

        assert_present(&site.sets_dir(), &earlier);
    }

    // 同じ筋で、記録を失った回そのものが 2 回目の飛び（全部の置き場を数え直す回）
    #[tokio::test]
    async fn st30_ahead_lost_record_on_the_second_jump_keeps_the_other_places_sets() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let plus = |date: NaiveDate, days| date.checked_add_days(Days::new(days)).unwrap();
        lay_daily(
            &site.sets_dir(),
            "default",
            1,
            day("2026-11-01"),
            before(today, 1),
        );
        round_on(&site, today).await.unwrap();
        let earlier = names_in(&site.sets_dir());
        let jumped = plus(today, 40);
        round_on(&site, jumped).await.unwrap();
        choose(&site, "E", FIRST);
        rounds_for(&site, plus(jumped, 1), 10).await;
        fs::remove_file(site.config().status_file()).unwrap();
        let second = plus(jumped, 10 + 40);
        round_at(&site, at_two(second), SetKind::Full)
            .await
            .unwrap();

        round_on(&site, plus(second, 1)).await.unwrap();

        assert_present(&site.sets_dir(), &earlier);
    }

    // code.md R16: 記録が無く置き場も読み切れない回は何も消さず、次の回で数え直す（D53 の 1 つ目）
    #[tokio::test]
    async fn st30_ahead_lost_record_with_an_unreadable_place_waits_to_recount() {
        let site = Site::new().await;
        let today = day("2026-12-04");
        let jumped = today.checked_add_days(Days::new(40)).unwrap();
        let laid = lay_daily(&site.sets_dir(), "default", 1, day("2026-11-01"), today);
        lay_daily(&site.sets_dir(), "default", 100, jumped, jumped);
        choose(&site, "E", FIRST);
        let lock = |mode| {
            fs::set_permissions(site.sets_dir(), fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o000);
        let unread = round_at(&site, at_two(jumped.succ_opt().unwrap()), SetKind::Full).await;
        lock(0o700);
        unread.unwrap();
        assert_eq!(site.status().last_attempt, None);

        for offset in 2..=3 {
            let date = jumped.checked_add_days(Days::new(offset)).unwrap();
            round_on(&site, date).await.unwrap();
        }

        assert_present(&site.sets_dir(), &names(&laid, |_| true));
    }
}
