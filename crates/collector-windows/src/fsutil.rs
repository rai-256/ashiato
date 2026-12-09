// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 置き場への書き込み。**書きかけで落ちても、前の中身か新しい中身のどちらかが残る。**
//!
//! `std::fs::write` はファイルを切り詰めてから書くので、その間に電源が落ちると
//! **空のファイルが残る**。印（`last-seen.txt`）と数え（`counters.json`）は
//! 空を「壊れている」として読むので、1 回の書きかけで以後の起動がすべて止まった
//! （review/code.md R18）。
use anyhow::Context as _;

/// 一時ファイルへ書いて同期してから置き換える。
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> anyhow::Result<()> {
    atomic_write_stamped(path, bytes).map(|_| ())
}

/// `atomic_write` と同じに書き、書いたファイルの時刻を返す（読めなければ `None`）。
/// 時刻は置き換える**前**に一時ファイルから読む: 置き換えた直後にほかのプロセスが消しても読める
/// （止める頼みの時刻。review/code.md R50）。名前を変えてもファイルの時刻は変わらない。
pub fn atomic_write_stamped(
    path: &std::path::Path,
    bytes: &[u8],
) -> anyhow::Result<Option<std::time::SystemTime>> {
    use std::io::Write as _;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).context("置き場を作れない")?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp).context("一時ファイルを作れない")?;
        f.write_all(bytes).context("一時ファイルへ書けない")?;
        // **置き換える前に同期する** —— 名前だけが先に見えて中身が空、を防ぐ
        f.sync_all().context("一時ファイルを同期できない")?;
    }
    let written = std::fs::metadata(&tmp).and_then(|m| m.modified()).ok();
    std::fs::rename(&tmp, path).context("置き換えられない")?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// 置き換えた後は新しい中身だけが残り、一時ファイルは残らない。
    #[test]
    fn atomic_write_replaces_and_leaves_no_tmp() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-fs-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let path = dir.join("a.txt");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert!(!path.with_extension("tmp").exists());
    }

    /// 返す時刻は置き換えた後のファイルの時刻と同じ（名前を変えても時刻は変わらない。review/code.md R50）。
    #[test]
    fn atomic_write_stamped_returns_the_written_file_time() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-fs-")
            .tempdir()
            .unwrap();
        let path = tmp.path().join("a.txt");
        let stamped = atomic_write_stamped(&path, b"one").unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(stamped, Some(modified));
    }
}
