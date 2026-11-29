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
