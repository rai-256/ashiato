// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 原本と書庫の写しの段（ST30 / design D2・D11・D14・D31（仮）・D40（仮））。
//!
//! 置き場を歩き、相対の場所・大きさ・SHA-256 を前の回の目録と比べて「増えた・消えた」を決める。
//! 増分の組には増えたものだけを写す。完全の組には全部を置き、前の完全と同じ中身は
//! 前の完全の組のファイルとのハードリンクにする（作れなければ写す）。**元の置き場のファイルとはリンクしない。**
//! 組に写し終えたファイル（大きさと SHA-256 が合う）は写し直さないので、途中で止まった回は続きから進む。
//!
//! ここの誤り（`io::Error`）は場所もファイルの名前も持たない。目録の相対の場所は組の外に出さない。

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::encryption::{
    encrypt_file_with_stop, key_fingerprint, verify_encrypted_file, EncryptionKey, FileMark,
};
use super::plan::SetKind;
use crate::service::StopSignal;

/// 組の中の原本の写しのフォルダ（D21（仮））。
pub const MEDIA_SUBDIR: &str = "media";
/// 組の中の書庫の写しのフォルダ（D21（仮））。
pub const ARCHIVE_COPY_SUBDIR: &str = "archive-copy";
/// 原本の置き場の、書いている途中のファイルのフォルダ（写さない。D2）。
const INCOMING: &str = ".incoming";
const BUFFER_BYTES: usize = 64 * 1024;

/// 目録の 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// 置き場からの相対の場所（区切りは `/`）。
    pub path: String,
    /// 大きさ（バイト）。
    pub size: u64,
    /// 中身の SHA-256（16 進）。
    pub sha256: String,
}

/// 置き場 1 つ分の目録。どの並びも相対の場所の順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeManifest {
    /// この回の時点で置き場にある全部。次の回はこれと比べる。
    pub files: Vec<FileEntry>,
    /// 前の回から増えた（中身が変わったものを含む）。
    pub added: Vec<FileEntry>,
    /// 前の回にあって、この回には無い相対の場所。
    pub removed: Vec<String>,
}

/// この段が返す目録の断片。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilesManifest {
    pub media: TreeManifest,
    pub archive_copy: TreeManifest,
    /// 置き場の中にあって辿らなかったリンクの数。
    pub skipped_links: u64,
    /// 名前が UTF-8 でないので写さなかったファイルとフォルダの数（D48（仮）。code.md R10）。
    #[serde(default)]
    pub skipped_names: u64,
}

/// 中身を共有する元にする、1 つ前の完全の組。
#[derive(Debug, Clone, Copy)]
pub struct PreviousFull<'a> {
    pub dir: &'a Path,
    pub files: &'a FilesManifest,
}

/// 1 つの中身を 2 つの名前で指す形を作る（本番は `std::fs::hard_link`）。
pub type Linker = fn(&Path, &Path) -> io::Result<()>;

/// この段の入力。
#[derive(Debug, Clone, Copy)]
pub struct FilesStage<'a> {
    pub kind: SetKind,
    /// 書いている組のフォルダ。
    pub set_dir: &'a Path,
    /// 原本の置き場。
    pub media_dir: Option<&'a Path>,
    /// 書庫の写しの置き場。
    pub archive_copy_dir: Option<&'a Path>,
    /// 1 つ前の取れた回の目録（無ければ全部が「増えた」）。
    pub previous: Option<&'a FilesManifest>,
    /// 完全の回だけが使う。
    pub previous_full: Option<PreviousFull<'a>>,
    pub link: Linker,
    /// サーバが止まる知らせ。来たら途中でやめて失敗にする（code.md R23）。
    pub stop: &'a StopSignal,
    pub encryption: Option<&'a EncryptionKey>,
    /// 前の完全が暗号化されているときだけ共有を許す。
    pub previous_full_fingerprint: Option<&'a str>,
}

/// 原本と書庫の写しを組に置き、目録の断片を返す。
///
/// 前の回にファイルのあった置き場が見えないときは失敗にする（外したドライブを「全部消えた」と数えない）。
pub fn copy_files(stage: &FilesStage<'_>) -> io::Result<FilesManifest> {
    let mut skipped = Skipped::default();
    let media = copy_tree(
        stage,
        MEDIA_SUBDIR,
        stage.media_dir,
        |m| &m.media,
        &mut skipped,
    )?;
    let archive_copy = copy_tree(
        stage,
        ARCHIVE_COPY_SUBDIR,
        stage.archive_copy_dir,
        |m| &m.archive_copy,
        &mut skipped,
    )?;
    Ok(FilesManifest {
        media,
        archive_copy,
        skipped_links: skipped.links,
        skipped_names: skipped.names,
    })
}

fn by_path(files: &[FileEntry]) -> BTreeMap<&str, &FileEntry> {
    files.iter().map(|f| (f.path.as_str(), f)).collect()
}

fn copy_tree(
    stage: &FilesStage<'_>,
    subdir: &str,
    source: Option<&Path>,
    tree_of: fn(&FilesManifest) -> &TreeManifest,
    skipped: &mut Skipped,
) -> io::Result<TreeManifest> {
    let previous = stage
        .previous
        .map(|m| by_path(&tree_of(m).files))
        .unwrap_or_default();
    let shared = match (stage.kind, stage.previous_full) {
        (SetKind::Full, Some(full)) => Some((full.dir.join(subdir), &tree_of(full.files).files)),
        _ => None,
    };
    let shared = shared
        .as_ref()
        .map(|(dir, files)| (dir.as_path(), by_path(files)));

    let found = match source {
        Some(root) => walk(root, skipped)?,
        None => None,
    };
    if found.is_none() && !previous.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "前の回に写したファイルのある置き場が見えない",
        ));
    }

    let mut current = Vec::new();
    for (path, from) in found.unwrap_or_default() {
        if let Some((size, sha256)) = digest_if_present(&from, stage.stop)? {
            current.push((FileEntry { path, size, sha256 }, from));
        }
    }
    let wanted = |entry: &FileEntry| {
        stage.kind == SetKind::Full || previous.get(entry.path.as_str()) != Some(&entry)
    };

    let target = stage.set_dir.join(subdir);
    create_private_dirs(&target)?;
    // 続きの組に残った、この回の目録に載らないファイルは組に残さない
    prune(
        &target,
        &current
            .iter()
            .filter(|(entry, _)| wanted(entry))
            .map(|(entry, _)| target.join(&entry.path))
            .collect(),
    )?;

    let mut files = Vec::new();
    for (entry, from) in current {
        if !wanted(&entry) {
            files.push(entry);
            continue;
        }
        let to = target.join(&entry.path);
        if holds_encrypted(&to, &entry, stage.encryption, stage.stop)? {
            files.push(entry);
            continue;
        }
        // 残っているファイルは前の組と中身を共有しうるので、上から書かずに外してから作る
        remove_if_present(&to)?;
        if let Some(parent) = to.parent() {
            create_private_dirs(parent)?;
        }
        if let Some((dir, known)) = &shared {
            let same_encryption = stage.encryption.is_none()
                && stage.previous_full_fingerprint.is_none()
                || stage
                    .encryption
                    .zip(stage.previous_full_fingerprint)
                    .is_some_and(|(key, fingerprint)| key_fingerprint(key) == fingerprint);
            if same_encryption {
                let old = dir.join(&entry.path);
                // 前の組の中で壊れたものは共有せず、元の置き場から写し直す
                if known.get(entry.path.as_str()) == Some(&&entry)
                    && holds_encrypted(&old, &entry, stage.encryption, stage.stop)?
                    && (stage.link)(&old, &to).is_ok()
                {
                    files.push(entry);
                    continue;
                }
            }
        }
        // 目録には実際に写した中身を載せる。歩いた後に消えたものは、この回には無い
        if let Some((size, sha256)) = match stage.encryption {
            Some(key) => encrypt_if_present(&from, &to, key, stage.stop)?,
            None => copy_if_present(&from, &to, stage.stop)?,
        } {
            files.push(FileEntry {
                size,
                sha256,
                ..entry
            });
        }
    }

    let added = files
        .iter()
        .filter(|f| previous.get(f.path.as_str()) != Some(f))
        .cloned()
        .collect();
    let now = by_path(&files);
    let removed = previous
        .keys()
        .filter(|path| !now.contains_key(*path))
        .map(|path| (*path).to_owned())
        .collect();
    Ok(TreeManifest {
        files,
        added,
        removed,
    })
}

fn encrypt_if_present(
    from: &Path,
    to: &Path,
    key: &EncryptionKey,
    stop: &StopSignal,
) -> io::Result<Option<(u64, String)>> {
    match fs::symlink_metadata(from) {
        Ok(metadata) if metadata.is_file() => {
            encrypt_file_with_stop(from, to, key, || stop.is_requested()).map(Some)
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
    .map(|mark| mark.map(|mark| (mark.size, mark.sha256)))
}

fn holds_encrypted(
    path: &Path,
    entry: &FileEntry,
    key: Option<&EncryptionKey>,
    stop: &StopSignal,
) -> io::Result<bool> {
    match key {
        Some(key) => {
            if !path.is_file() {
                return Ok(false);
            }
            let expected = FileMark {
                size: entry.size,
                sha256: entry.sha256.clone(),
            };
            verify_encrypted_file(path, key, &expected, &mut || stop.is_requested())
                .map(|_| true)
                .or_else(|error| {
                    if error.kind() == io::ErrorKind::NotFound {
                        Ok(false)
                    } else {
                        Ok(false)
                    }
                })
        }
        None => holds(path, entry, stop),
    }
}

/// 完全の回が新しく書く原本の大きさの見込み（D4）: 2 つの置き場のファイルのうち、前の完全の組にも
/// 引き継ぐ書きかけの組 `partial` にも、同じ相対の場所と大きさで無いものの和。中身は読まない。
pub fn unshared_bytes(
    media_dir: Option<&Path>,
    archive_copy_dir: Option<&Path>,
    previous_full: Option<&FilesManifest>,
    partial: Option<&Path>,
) -> io::Result<u64> {
    let trees = [
        (
            MEDIA_SUBDIR,
            media_dir,
            previous_full.map(|m| &m.media.files),
        ),
        (
            ARCHIVE_COPY_SUBDIR,
            archive_copy_dir,
            previous_full.map(|m| &m.archive_copy.files),
        ),
    ];
    let mut total = 0_u64;
    for (subdir, source, shared) in trees {
        let Some(root) = source else {
            continue;
        };
        let shared = shared.map(|files| by_path(files)).unwrap_or_default();
        for (path, from) in walk(root, &mut Skipped::default())?.unwrap_or_default() {
            let Some(size) = size_if_present(&from)? else {
                continue;
            };
            let copied = match partial {
                Some(set) => size_if_present(&set.join(subdir).join(&path))? == Some(size),
                None => false,
            };
            if !copied && shared.get(path.as_str()).map(|f| f.size) != Some(size) {
                total = total.saturating_add(size);
            }
        }
    }
    Ok(total)
}

/// フォルダの下の普通のファイルの大きさの和。
pub fn tree_bytes(root: &Path) -> io::Result<u64> {
    let mut total = 0_u64;
    for path in walk(root, &mut Skipped::default())?
        .unwrap_or_default()
        .into_values()
    {
        total = total.saturating_add(size_if_present(&path)?.unwrap_or(0));
    }
    Ok(total)
}

fn size_if_present(path: &Path) -> io::Result<Option<u64>> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(Some(m.len())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// 歩いて写さなかったものの数。
#[derive(Debug, Default)]
struct Skipped {
    links: u64,
    names: u64,
}

/// 置き場の下の普通のファイルを、相対の場所の順に返す。置き場そのものが無ければ `None`。
/// 直下の `.incoming` は見ない。リンクは辿らずに数える（置き場の外のものを組に入れない）。
/// 名前が UTF-8 でないファイルとフォルダは、目録に書けないので写さずに数える（1 つのために回の全部を
/// 失敗にしない。D48（仮）。code.md R10）。
fn walk(root: &Path, skipped: &mut Skipped) -> io::Result<Option<BTreeMap<String, PathBuf>>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if prefix.is_empty() {
                    return Ok(None);
                }
                continue;
            }
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                skipped.names += 1;
                continue;
            };
            if prefix.is_empty() && name == INCOMING {
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            let relative = format!("{prefix}{name}");
            if file_type.is_symlink() {
                skipped.links += 1;
            } else if file_type.is_dir() {
                pending.push((entry.path(), format!("{relative}/")));
            } else if file_type.is_file() {
                found.insert(relative, entry.path());
            }
        }
    }
    Ok(Some(found))
}

/// ファイルかリンクを消す。リンクの先には触らない（Windows のフォルダへのリンクは `remove_file` で消せない）。
pub(super) fn remove_entry(path: &Path) -> io::Result<()> {
    fs::remove_file(path).or_else(|error| {
        if fs::symlink_metadata(path)?.file_type().is_symlink() {
            fs::remove_dir(path)
        } else {
            Err(error)
        }
    })
}

/// 組のフォルダの下の、`keep` に無いファイルを消す。
fn prune(dir: &Path, keep: &HashSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            prune(&path, keep)?;
        } else if !keep.contains(&path) {
            remove_entry(&path)?;
        }
    }
    Ok(())
}

/// 大きさと SHA-256。読みながら数える。
fn digest(
    mut from: impl Read,
    stop: &StopSignal,
    mut to: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; BUFFER_BYTES];
    let mut size = 0_u64;
    loop {
        if stop.is_requested() {
            return Err(io::Error::other("サーバが止まる"));
        }
        let read = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buffer[..read]);
        to(&buffer[..read])?;
        size += read as u64;
    }
    Ok((size, format!("{:x}", hasher.finalize())))
}

fn open_if_present(path: &Path) -> io::Result<Option<File>> {
    match File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn digest_if_present(path: &Path, stop: &StopSignal) -> io::Result<Option<(u64, String)>> {
    open_if_present(path)?
        .map(|file| digest(file, stop, |_| Ok(())))
        .transpose()
}

/// そこに普通のファイルがあり、大きさと SHA-256 が目録と合う。
fn holds(path: &Path, entry: &FileEntry, stop: &StopSignal) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.len() == entry.size => {}
        Ok(_) => return Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    }
    Ok(digest_if_present(path, stop)?.is_some_and(|(_, sha256)| sha256 == entry.sha256))
}

/// 新しいファイルへ写してディスクに落とし、写した大きさと SHA-256 を返す。元が無ければ `None`。
fn copy_if_present(from: &Path, to: &Path, stop: &StopSignal) -> io::Result<Option<(u64, String)>> {
    let Some(source) = open_if_present(from)? else {
        return Ok(None);
    };
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut target = options.open(to)?;
    let written = digest(source, stop, |chunk| target.write_all(chunk))?;
    target.sync_all()?;
    Ok(Some(written))
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// 持ち主だけが入れるフォルダを作る（unix は 0700。Windows は置き場の権限に従う）。
fn create_private_dirs(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(dir)
}
