//! `tree.rs` の試験（本物の Windows で走る）。準備に `icacls`・`whoami`・`mklink` を使う。

use super::*;
use crate::read_directory_security;
use std::fs;
use std::os::windows::fs::OpenOptionsExt as _;
use std::process::Command;
use std::time::Instant;

/// `NT SERVICE\TrustedInstaller`（どの Windows にもあるサービスの SID）。
const SERVICE: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

fn temporary(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("ashiato-close-{name}-"))
        .tempdir()
        .unwrap()
}

fn icacls(path: &Path, args: &[&str]) {
    let done = Command::new("icacls")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
}

fn assert_closed(path: &Path, protected: bool, flags: &str) {
    let (sddl, owner) = read_directory_security(&extended(path)).unwrap();
    let (is_protected, entries) = dacl_parts(&sddl).unwrap();
    assert_eq!(is_protected, protected, "{}: {sddl}", path.display());
    assert_eq!(
        entries,
        format!("(A;{flags};0x1301bf;;;{SERVICE})(A;{flags};FA;;;BA)(A;{flags};FA;;;SY)"),
        "{}: {sddl}",
        path.display()
    );
    assert!(
        [ADMINISTRATORS, SYSTEM, SERVICE].contains(&owner.as_str()),
        "{}: {owner}",
        path.display()
    );
}

fn me() -> String {
    let output = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    format!(
        "S-1-{}",
        text.rsplit("S-1-")
            .next()
            .unwrap()
            .trim_matches(['"', '\r', '\n'])
    )
}

#[test]
fn h627_closes_existing_files_and_owners_and_is_repeatable() {
    let folder = temporary("tree");
    let outside = temporary("outside");
    let root = folder.path().join("root");
    let deep = (0..12).fold(root.clone(), |path, n| {
        path.join(format!("{n}-{}", "d".repeat(30)))
    });
    fs::create_dir_all(extended(&deep)).unwrap();
    fs::write(extended(&deep.join("photo.jpg")), b"x").unwrap();
    fs::write(root.join("open.txt"), b"x").unwrap();
    fs::write(outside.path().join("kept.txt"), b"x").unwrap();
    // 中のファイルに、フォルダとは別の広い項目・切った受け継ぎ・本人の持ち物を残す
    let me = me();
    icacls(
        &root.join("open.txt"),
        &["/inheritance:d", "/grant", "*S-1-1-0:F"],
    );
    icacls(&root.join("open.txt"), &["/setowner", &format!("*{me}")]);
    icacls(&root, &["/grant", "*S-1-1-0:(OI)(CI)RX"]);
    // 外を指すリンクと、外にも名前があるファイル
    let junction = root.join("junction");
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&junction)
        .arg(outside.path())
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    fs::hard_link(outside.path().join("kept.txt"), root.join("linked.txt")).unwrap();
    let before = read_directory_security(&outside.path().join("kept.txt")).unwrap();
    let outside_before = read_directory_security(outside.path()).unwrap();
    // ほかのプログラムが共有なしで開いていても替えられる（動いている DB のファイル）
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(root.join("open.txt"))
        .unwrap();

    let first = close_directory_tree(&root, SERVICE, Place::State).unwrap();
    drop(held);
    // 根・12 のフォルダ・2 つのファイル・リンクそのもの
    assert_eq!((first.changed, first.linked), (16, 1), "{first:?}");
    assert_closed(&root, true, "OICI");
    assert_closed(&deep, false, "OICIID");
    assert_closed(&deep.join("photo.jpg"), false, "ID");
    assert_closed(&root.join("open.txt"), false, "ID");
    assert_eq!(
        read_directory_security(&outside.path().join("kept.txt")).unwrap(),
        before
    );
    assert_eq!(
        read_directory_security(outside.path()).unwrap(),
        outside_before
    );

    // 後から出来たファイルも同じ形で、走らせ直しは何も書かない
    fs::create_dir(root.join("later")).unwrap();
    fs::write(root.join("later").join("new.txt"), b"x").unwrap();
    icacls(&root.join("later"), &["/setowner", "*S-1-5-32-544", "/T"]);
    let second = close_directory_tree(&root, SERVICE, Place::State).unwrap();
    assert_eq!((second.changed, second.kept), (0, 18), "{second:?}");
    assert_closed(&root.join("later").join("new.txt"), false, "ID");
}

#[test]
fn h627_refuses_a_link_a_file_and_a_chosen_folder_of_another_owner() {
    let folder = temporary("refuse");
    let target = folder.path().join("target");
    fs::create_dir(&target).unwrap();
    fs::write(folder.path().join("file"), b"x").unwrap();
    let link = folder.path().join("link");
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let before = read_directory_security(&target).unwrap();
    for path in [link, folder.path().join("file"), folder.path().join("none")] {
        assert!(close_directory_tree(&path, SERVICE, Place::State).is_err());
    }
    assert_eq!(read_directory_security(&target).unwrap(), before);
}

fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// 短い名前（8.3）を含まない一時フォルダの場所。
fn real(path: &Path) -> PathBuf {
    let text = fs::canonicalize(path).unwrap();
    PathBuf::from(text.to_str().unwrap().trim_start_matches(r"\\?\"))
}

/// 前の版が作った形: 受け継がず、サービスの書きと `reader` の読みだけ。
fn older(path: &Path, owner: &str, reader: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("place.json"), b"x").unwrap();
    // 持ち主は先に替える（下の形にした後では、替える権限が無い）
    icacls(path, &["/setowner", &format!("*{owner}"), "/T"]);
    icacls(
        path,
        &[
            "/inheritance:r",
            "/grant:r",
            &format!("*{SERVICE}:(OI)(CI)M"),
            &format!("*{reader}:(OI)(CI)RX"),
        ],
    );
}

#[test]
fn h627_closes_a_backup_place_only_in_the_form_this_product_made() {
    const ADMINS: &str = "S-1-5-32-544";
    let folder = temporary("sets");
    let base = real(folder.path());
    let me = me();
    let refused = |path: &Path, target: &Path| {
        let before = read_directory_security(target).unwrap();
        assert!(close_directory_tree(path, SERVICE, Place::Sets).is_err());
        assert_eq!(read_directory_security(target).unwrap(), before);
    };
    // 受け継いだだけの権限・広い群の読み・信じる一覧に無い持ち主（LOCAL SERVICE）
    let inherited = base.join("inherited");
    fs::create_dir(&inherited).unwrap();
    icacls(&inherited, &["/setowner", &format!("*{ADMINS}")]);
    refused(&inherited, &inherited);
    for group in ["S-1-1-0", "S-1-5-11", "S-1-5-32-545"] {
        let wide = base.join(group);
        older(&wide, ADMINS, group);
        refused(&wide, &wide);
    }
    // 1 人の利用者でも、読みと実行のほかが付いていれば閉じない（書き・消す・権限や持ち主の変更）
    for mask in ["M", "F", "(W)", "(D)", "(DC)", "(WDAC)", "(WO)", "(RX,WEA)"] {
        let writable = base.join(format!("mask-{}", mask.replace(['(', ')', ','], "")));
        older(&writable, ADMINS, &me);
        let grant = format!("*{me}:(OI)(CI){mask}");
        icacls(&writable, &["/grant", &grant]);
        refused(&writable, &writable);
    }
    let foreign = base.join("foreign");
    older(&foreign, "S-1-5-19", &me);
    refused(&foreign, &foreign);
    // 親がリンクの道から来たら、行き先を閉じない
    let sets = base.join("keep").join("sets");
    older(&sets, ADMINS, &me);
    junction(&base.join("link"), &base.join("keep"));
    refused(&base.join("link").join("sets"), &sets);

    close_directory_tree(&sets, SERVICE, Place::Sets).unwrap();
    assert_closed(&sets, true, "OICI");
    assert_closed(&sets.join("place.json"), false, "ID");

    // 根だけ閉じて止まった跡でも、中まで見る
    icacls(&sets.join("place.json"), &["/grant", &format!("*{me}:R")]);
    let again = close_directory_tree(&sets, SERVICE, Place::Sets).unwrap();
    assert_eq!(again.changed, 1, "{again:?}");
    assert_closed(&sets.join("place.json"), false, "ID");

    // エクスプローラーの「続行」が、開いた利用者の項目を足した形
    icacls(&sets, &["/grant", &format!("*{me}:(OI)(CI)RX")]);
    close_directory_tree(&sets, SERVICE, Place::Sets).unwrap();
    assert_closed(&sets, true, "OICI");
    assert_closed(&sets.join("place.json"), false, "ID");
}

#[test]
fn h627_closes_a_moved_folder_only_when_it_holds_nothing_else() {
    let folder = temporary("moved");
    let base = real(folder.path());
    let moved = base.join("moved");
    fs::create_dir(&moved).unwrap();
    let layout = |parts: &[String], directory: bool| {
        if directory {
            parts == ["2026"]
        } else {
            parts.len() == 2 && parts[1].ends_with(".jpg")
        }
    };
    let people = [me()];
    let place = Place::Moved {
        people: &people,
        layout: &layout,
    };
    let refused = || {
        let before = read_directory_security(&moved).unwrap();
        assert!(close_directory_tree(&moved, SERVICE, place).is_err());
        assert_eq!(read_directory_security(&moved).unwrap(), before);
    };
    fs::create_dir(moved.join("2026")).unwrap();
    fs::write(moved.join("2026").join("a.jpg"), b"x").unwrap();
    icacls(&moved, &["/setowner", "*S-1-5-32-544", "/T"]);
    // サービスに書きが付いていない（設定の値だけで名指された）フォルダ
    refused();
    icacls(&moved, &["/grant", &format!("*{SERVICE}:(OI)(CI)M")]);
    // ほかの名前・本人の持ち物・リンク・空
    fs::write(moved.join("family.txt"), b"x").unwrap();
    refused();
    fs::remove_file(moved.join("family.txt")).unwrap();
    icacls(
        &moved.join("2026").join("a.jpg"),
        &["/setowner", "*S-1-5-19"],
    );
    refused();
    icacls(
        &moved.join("2026").join("a.jpg"),
        &["/setowner", "*S-1-5-32-544"],
    );
    fs::create_dir(base.join("other")).unwrap();
    junction(&moved.join("2026").join("b.jpg"), &base.join("other"));
    refused();
    fs::remove_dir(moved.join("2026").join("b.jpg")).unwrap();
    fs::rename(moved.join("2026").join("a.jpg"), base.join("a.jpg")).unwrap();
    refused();
    fs::rename(base.join("a.jpg"), moved.join("2026").join("a.jpg")).unwrap();
    close_directory_tree(&moved, SERVICE, place).unwrap();
    assert_closed(&moved, true, "OICI");
    assert_closed(&moved.join("2026").join("a.jpg"), false, "ID");
}

#[test]
fn h627_a_folder_swapped_for_a_link_does_not_lead_outside() {
    let folder = temporary("swap");
    let base = real(folder.path());
    let root = base.join("root");
    let outside = base.join("outside");
    for directory in [root.join("sub").join("deep"), outside.join("deep")] {
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("file"), b"x").unwrap();
        fs::write(directory.parent().unwrap().join("near"), b"x").unwrap();
    }
    let seen = [
        outside.clone(),
        outside.join("near"),
        outside.join("deep"),
        outside.join("deep").join("file"),
    ];
    let read = || {
        seen.each_ref()
            .map(|path| read_directory_security(path).unwrap())
    };
    let before = read();
    let handle = Rc::new(open_root(&root, Place::State).unwrap());
    let mut swapped = 0;
    // 中の名前を読んだ後・中を開く前に、読んだフォルダそのものを外へのリンクに替える
    close_from(&handle, &root, SERVICE, &mut |path| {
        if path == root.join("sub") {
            fs::rename(path, root.join("away")).unwrap();
            junction(path, &outside);
            swapped += 1;
        }
    })
    .unwrap();
    assert_eq!(swapped, 1);
    assert_eq!(read(), before);
    assert_closed(&root.join("away").join("near"), false, "ID");
    assert_closed(&root.join("away").join("deep").join("file"), false, "ID");
}

/// サーバは毎週の組で、変わらない原本を前の組と同じ中身のまま別の名前で指す。
#[test]
fn h627_files_shared_between_sets_are_closed() {
    let folder = temporary("shared");
    let root = folder.path().join("root");
    for name in ["one", "two"] {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    let first = root.join("one").join("a.jpg");
    let second = root.join("two").join("a.jpg");
    fs::write(&first, b"x").unwrap();
    icacls(&first, &["/grant", &format!("*{}:R", me())]);
    fs::hard_link(&first, &second).unwrap();
    let closed = close_directory_tree(&root, SERVICE, Place::State).unwrap();
    assert_eq!(closed.linked, 0, "{closed:?}");
    assert_closed(&first, false, "ID");
    assert_closed(&second, false, "ID");
    // 中に 2 つ、外に 1 つの名前がある物は替えない
    let inner = [
        root.join("one").join("b.jpg"),
        root.join("two").join("b.jpg"),
    ];
    let outer = folder.path().join("b.jpg");
    fs::write(&outer, b"x").unwrap();
    for name in &inner {
        fs::hard_link(&outer, name).unwrap();
    }
    let before = read_directory_security(&outer).unwrap();
    let closed = close_directory_tree(&root, SERVICE, Place::State).unwrap();
    assert_eq!(closed.linked, 1, "{closed:?}");
    assert_eq!(read_directory_security(&outer).unwrap(), before);
    fs::remove_file(&outer).unwrap();
    close_directory_tree(&root, SERVICE, Place::State).unwrap();
    assert_closed(&inner[0], false, "ID");
    assert_eq!(
        close_directory_tree(&root, SERVICE, Place::State)
            .unwrap()
            .changed,
        0
    );
}

/// 件数を増やしたときの時間を出す（`ASHIATO_CLOSE_TREE_FILES` で件数を替える）。
#[test]
#[allow(clippy::print_stdout)]
fn h627_reports_the_time_for_many_files() {
    let count: usize = std::env::var("ASHIATO_CLOSE_TREE_FILES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2_000);
    let folder = temporary("many");
    for index in 0..count {
        let directory = folder.path().join(format!("{:02x}", index % 256));
        if index < 256 {
            fs::create_dir(&directory).unwrap();
        }
        fs::write(directory.join(format!("{index}.jpg")), b"x").unwrap();
    }
    let started = Instant::now();
    let first = close_directory_tree(folder.path(), SERVICE, Place::State).unwrap();
    let closing = started.elapsed();
    let started = Instant::now();
    let second = close_directory_tree(folder.path(), SERVICE, Place::State).unwrap();
    println!(
        "記録: 権限の付け直し files={count} first_ms={} again_ms={}",
        closing.as_millis(),
        started.elapsed().as_millis()
    );
    assert_eq!(first.changed as usize, count + count.min(256) + 1);
    assert_eq!(second.changed, 0);
}
