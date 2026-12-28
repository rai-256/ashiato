//! 拠点内のバックアップの置き場を選ぶ口 `backup-dir`（ST30 D19・D34（仮）・D37（仮））。
//! ここは場所の確かめ・命令・設定の鍵・出力の文を決めるだけで、ファイルを書く・命令を起こすのは `main.rs`。
//! 置き場の中の組は、写さない・動かさない・消さない（D36（仮））。

use crate::commands::{self, SetupCommand};
use crate::layout::Layout;
use rand::{rngs::OsRng, RngCore as _};
use serde_json::{json, Value};

/// `settings\server.json` の鍵（サーバが読む名前。D21（仮））。値は本人が選んだフォルダ。
pub const CHOSEN_DIR_KEY: &str = "ASHIATO_BACKUP_CHOSEN_DIR";
/// 同じく、選ぶたびに新しく作る置き場の印。
pub const CHOSEN_ID_KEY: &str = "ASHIATO_BACKUP_CHOSEN_ID";
/// 組の置き場の直下の印のファイル。
pub const PLACE_MARK: &str = "place.json";
/// 既定の置き場に戻す引数。
pub const DEFAULT_TARGET: &str = "default";
/// 権限を付けて読み返せない置き場を断る文（D37（仮））。
pub const ACL_REFUSED: &str = "この置き場には権限を付けられない";
const SAME_DRIVE_NOTICE: &str = "同じドライブです。ドライブの故障は守りません";
/// `repair` は設定のファイルが無いときに走るので、前に選んでいた置き場を知らない。
pub const REPAIR_NOTICE: &str =
    "バックアップの置き場を選んでいた場合は、画面の設定のバックアップの節または `backup-dir` で選び直してください";

/// Windows の場所の区切りごとの名前。名前の終わりの `.` と空白は Windows が落とすので落とす。
/// `.`・`..` のような、点と空白だけの名前は `None`。
fn components(path: &str) -> Option<Vec<&str>> {
    path.split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| Some(part.trim_end_matches(['.', ' '])).filter(|part| !part.is_empty()))
        .collect()
}

/// 選ぼうとしたフォルダの形を確かめ（D37（仮））、区切りをそろえた場所を返す。
/// ドライブの文字で始まる絶対の場所だけを受け、状態の置き場とプログラムの置き場の中は断る。
pub fn check_folder(folder: &str, layout: &Layout) -> Result<String, String> {
    let path = drive_path(folder)?;
    let parts = components(&path).unwrap_or_default();
    for (own, what) in [
        (layout.state_dir, "状態の置き場"),
        (layout.program_dir, "プログラムの置き場"),
    ] {
        let own = components(own).unwrap_or_default();
        let inside = parts.len() >= own.len()
            && own
                .iter()
                .zip(&parts)
                .all(|(a, b)| a.to_lowercase() == b.to_lowercase());
        if inside {
            return Err(format!("{what}の中は選べません: {folder}"));
        }
    }
    Ok(path)
}

/// ドライブの文字で始まる絶対の場所だけを受け、区切りをそろえて返す。場所には触らない（ネットワークの場所に、
/// 管理者の権限で繋ぎに行かない）。
pub fn drive_path(folder: &str) -> Result<String, String> {
    let forward = folder.replace('/', "\\");
    if forward.starts_with(r"\\") {
        return Err(format!("ネットワークの場所は選べません: {folder}"));
    }
    let not_absolute =
        || format!("ドライブの文字で始まる絶対の場所（例: E:\\keep）を指定してください: {folder}");
    let bytes = forward.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || &bytes[1..3] != br":\" {
        return Err(not_absolute());
    }
    let parts = components(&forward).ok_or_else(not_absolute)?;
    Ok(if parts.len() == 1 {
        format!(r"{}\", parts[0])
    } else {
        parts.join("\\")
    })
}

/// リンクを解いた場所（`std::fs::canonicalize`）の `\\?\` を外す。ネットワークは `\\` の形に戻す。
pub fn plain_path(resolved: &str) -> String {
    if let Some(share) = resolved.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    resolved
        .strip_prefix(r"\\?\")
        .unwrap_or(resolved)
        .to_owned()
}

/// PowerShell の単一引用符の中身にする（PowerShell は曲がった単一引用符も引用符と読む）。
pub(crate) fn quoted(value: &str) -> String {
    let mut text = String::from('\'');
    for c in value.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            text.push(c);
        }
        text.push(c);
    }
    text.push('\'');
    text
}

/// 確かめた後の場所のドライブの種類を聞く命令。
pub fn drive_type_command(folder: &str) -> SetupCommand {
    let root = format!(r"{}\", folder.get(..2).unwrap_or(folder));
    SetupCommand::powershell(format!(
        "[System.IO.DriveInfo]::new({}).DriveType",
        quoted(&root)
    ))
}

/// ドライブの種類（`drive_type_command` の出力）を確かめる。ネットワークのドライブは断る。
pub fn check_drive_type(output: &str) -> Result<(), String> {
    match output.trim() {
        "Network" => Err("ネットワークのドライブは選べません".into()),
        // 割り当てたネットワークのドライブは、管理者に上がった側からは見えないことがある
        "NoRootDirectory" => {
            Err("ドライブが見つかりません（ネットワークのドライブは選べません）".into())
        }
        "" => Err("ドライブの種類を読めません".into()),
        _ => Ok(()),
    }
}

pub fn same_drive(left: &str, right: &str) -> bool {
    match (left.get(..2), right.get(..2)) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        _ => false,
    }
}

fn join(folder: &str, name: &str) -> String {
    format!(r"{}\{name}", folder.trim_end_matches('\\'))
}

/// 系統の組の置き場の名前（`sets`・開発版は `sets-dev`）。
fn sets_name(layout: &Layout) -> &str {
    layout
        .backup_sets_dir
        .rsplit_once('\\')
        .map_or(layout.backup_sets_dir, |(_, name)| name)
}

/// 選んだフォルダの下の組の置き場。
pub fn chosen_sets_dir(layout: &Layout, folder: &str) -> String {
    join(&join(folder, "ashiato-backups"), sets_name(layout))
}

/// 組の置き場までに要るフォルダを、浅い順に（ドライブの根は除く）。無いものだけを作る。
pub fn directories_to_make(layout: &Layout, folder: &str) -> Vec<String> {
    let sets = chosen_sets_dir(layout, folder);
    let mut parts = sets.split('\\');
    let mut path = parts.next().unwrap_or_default().to_owned();
    parts
        .map(|part| {
            path = format!(r"{path}\{part}");
            path.clone()
        })
        .collect()
}

/// 組の置き場の権限（既定の置き場と同じ）: 持ち主は管理者、親から受け継がず、サーバのサービスが書き、
/// ほかは管理者と SYSTEM だけが開ける（issue #627）。
/// 持ち主が管理者か SYSTEM の置き場だけを書き換える —— ほかの利用者が作ったフォルダは、中に自分の権限を持つ物を
/// 置けるので受け入れない。この回に作った直後の置き場だけは、作った管理者（`creator`）の持ち物も受ける。
/// リンクと、リンク越しの先も書き換えない。
pub fn sets_acl_command(layout: &Layout, path: &str, creator: Option<&str>) -> SetupCommand {
    replace_command(layout, path, &sets_entries(layout), creator)
}

fn sets_entries(layout: &Layout) -> [commands::AclEntry; 3] {
    commands::content_entries(layout.server_service)
}

fn replace_command(
    layout: &Layout,
    path: &str,
    entries: &[commands::AclEntry],
    creator: Option<&str>,
) -> SetupCommand {
    let service_sid = commands::service_sid(layout.server_service);
    let trusted_owners = [commands::ADMINISTRATORS, commands::SYSTEM, &service_sid]
        .into_iter()
        .chain(creator)
        .collect::<Vec<_>>();
    commands::replace_acl_command(path, entries, &trusted_owners)
}

/// 置き場の権限を SDDL（DACL だけ）で読む命令。
pub fn describe_acl_command(path: &str) -> SetupCommand {
    commands::privileged_acl_script(&format!(
        "[AshiatoRestorePrivilege]::Describe({})",
        quoted(path)
    ))
}

/// 設定から読んだ本人の SID を、式と ACL に使える形か確かめる（設定はサーバのサービスが書ける）。
pub fn is_sid(value: &str) -> bool {
    value.strip_prefix("S-1-").is_some_and(|rest| {
        rest.split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// SDDL の DACL を「受け継ぎを切っているか」と、受け継ぎの印（`ID`）を除いた項目の並びにする。
fn dacl_entries(sddl: &str) -> Option<(bool, Vec<String>)> {
    let rest = sddl.trim().strip_prefix("D:")?;
    let (flags, entries) = rest.split_at(rest.find('(')?);
    let mut entries = entries
        .strip_prefix('(')?
        .strip_suffix(')')?
        .split(")(")
        .map(|entry| {
            let mut fields = entry.split(';').map(str::to_owned).collect::<Vec<_>>();
            if let Some(inheritance) = fields.get_mut(1) {
                // 印は 2 文字ずつ
                *inheritance = inheritance
                    .as_bytes()
                    .chunks(2)
                    .filter(|flag| *flag != b"ID")
                    .flat_map(|flag| flag.iter().map(|b| char::from(*b)))
                    .collect();
            }
            fields.join(";")
        })
        .collect::<Vec<_>>();
    entries.sort();
    Some((flags.contains('P'), entries))
}

/// 読み返した組の置き場の権限が、親から受け継がず、既定の置き場と同じ項目を持つか（D37（仮））。
/// 権限を持たないファイルシステム（項目が無い）は同じと読まない。
pub fn same_acl(default_sddl: &str, chosen_sddl: &str) -> bool {
    match (dacl_entries(default_sddl), dacl_entries(chosen_sddl)) {
        (Some((_, default)), Some((protected, chosen))) => protected && default == chosen,
        _ => false,
    }
}

/// 無い組の置き場を、権限（持ち主は管理者・サービスと管理者と SYSTEM だけ・受け継がない）を付けて作る命令。
/// 作ってから絞るのでは、その間にほかの利用者が中に物を置ける（code.md R21）。
pub fn create_sets_command(layout: &Layout, path: &str) -> SetupCommand {
    let entries = sets_entries(layout)
        .iter()
        .map(|(sid, mask, _)| format!("(A;OICI;0x{mask:x};;;{sid})"))
        .collect::<Vec<_>>()
        .concat();
    commands::privileged_acl_script(&format!(
        "[AshiatoRestorePrivilege]::Create({}, {})",
        quoted(path),
        quoted(&format!("O:BAD:P{entries}"))
    ))
}

/// 前からある組の置き場を使えるか（権限を書き換える前に見る）。このインストーラが作った置き場なら、既定の
/// 置き場と同じ権限で受け継ぎも切れている。違う置き場には、ほかの利用者が物を置けた（code.md R21）。
/// 前の版が作った形は、この前に今の形へ閉じてある（issue #627）。
pub fn check_existing_acl(default_sddl: &str, existing_sddl: &str) -> Result<(), String> {
    if same_acl(default_sddl, existing_sddl) {
        Ok(())
    } else {
        Err("前からある組の置き場の権限が、既定の置き場と違う".into())
    }
}

/// 組の置き場の中身（印を書く前）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceContents {
    pub empty: bool,
    /// 印 `place.json` が普通のファイル（リンクでない）としてある。
    pub has_mark: bool,
}

/// 印を書いてよい中身か。この回に作った置き場は空のはず。前からある置き場は、空か、前の印がある
/// （前に選び終えた跡）ときだけ使う（code.md R21）。
pub fn check_contents(created: bool, contents: PlaceContents) -> Result<(), String> {
    match contents {
        PlaceContents { empty: true, .. } => Ok(()),
        PlaceContents { has_mark: true, .. } if !created => Ok(()),
        _ => Err("組の置き場に知らないファイルがあるので止めます".into()),
    }
}

/// 断るときの片付けの 1 手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleanup {
    RemoveFile(String),
    /// 消してから、前の中身で書き直す（前からあった置き場の印を戻す。code.md R9）。
    RestoreFile(String, Vec<u8>),
    /// 空のフォルダだけを消す（中に何かあれば残る）。
    RemoveEmptyDirectory(String),
}

/// この回に作ったもの（`created`。浅い順）だけを片付ける手順。前からあったフォルダ・組・印は消さない。
pub fn cleanup_steps(created: &[String], sets: &str) -> Vec<Cleanup> {
    let mut steps = Vec::new();
    if created.iter().any(|path| path == sets) {
        steps.push(Cleanup::RemoveFile(join(sets, PLACE_MARK)));
    }
    steps.extend(
        created
            .iter()
            .rev()
            .map(|path| Cleanup::RemoveEmptyDirectory(path.clone())),
    );
    steps
}

/// 書き換える前の置き場の印。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkBefore {
    /// 印に触れる前に断った。
    Untouched,
    /// 印は無かった。
    Absent,
    /// 前の印の中身。
    Was(Vec<u8>),
}

/// 置き場を作り終えた後に断るときの片付け（印をどこまで書き換えたかで決まる）。
pub fn refused_steps(created: &[String], sets: &str, before: &MarkBefore) -> Vec<Cleanup> {
    match before {
        MarkBefore::Untouched => cleanup_steps(created, sets),
        MarkBefore::Absent => failed_mark_steps(created, sets, None),
        MarkBefore::Was(bytes) => failed_mark_steps(created, sets, Some(bytes)),
    }
}

/// 印を書き換え始めた後に断るときの片付け。`before` は書き換える前の印の中身（無かったなら `None`）。
/// この回に作った置き場は [`cleanup_steps`] のまま。前からあった置き場は、印を前の中身に戻す（前に選んで
/// いた置き場なら、設定の印と合ったままにする）か、前に無かったなら書いた印だけを消す（code.md R9）。
fn failed_mark_steps(created: &[String], sets: &str, before: Option<&[u8]>) -> Vec<Cleanup> {
    if created.iter().any(|path| path == sets) {
        return cleanup_steps(created, sets);
    }
    let mark = join(sets, PLACE_MARK);
    let mut steps = vec![match before {
        Some(bytes) => Cleanup::RestoreFile(mark, bytes.to_vec()),
        None => Cleanup::RemoveFile(mark),
    }];
    steps.extend(cleanup_steps(created, sets));
    steps
}

/// 設定に書かれた、組に写す元の置き場（サーバが読む鍵。既定は状態の置き場の中なので [`check_folder`] が断る）。
pub const SOURCE_KEYS: [(&str, &str); 2] = [
    ("ASHIATO_MEDIA_DIR", "原本の置き場"),
    ("ASHIATO_ARCHIVE_COPY_DIR", "書庫の写しの置き場"),
];

/// 選ぶフォルダの組の置き場（`<フォルダ>\ashiato-backups`）が、組に写す元の置き場の中になるか、元の置き場が
/// その中にあれば断る（前の組を次の組に写し続ける・保持が元の置き場を消す。code.md R11）。
fn check_sources(folder: &str, settings: &Value) -> Result<(), String> {
    let backups = join(folder, "ashiato-backups");
    let backups = components(&backups).unwrap_or_default();
    let within = |outer: &[&str], inner: &[&str]| {
        inner.len() >= outer.len()
            && outer
                .iter()
                .zip(inner)
                .all(|(a, b)| a.to_lowercase() == b.to_lowercase())
    };
    for (key, what) in SOURCE_KEYS {
        let Some(source) = settings[key].as_str().filter(|value| !value.is_empty()) else {
            continue;
        };
        let source = components(source).unwrap_or_default();
        if source.is_empty() {
            continue;
        }
        if within(&source, &backups) || within(&backups, &source) {
            return Err(format!("{what}と重なる場所は選べません: {folder}"));
        }
    }
    Ok(())
}

/// 場所の確かめを通ったフォルダ。[`SelectedFolder::check`] でだけ作れる —— 写す元との重なりを確かめずに
/// 置き場を用意できない（code.md R19）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedFolder {
    resolved: String,
}

impl SelectedFolder {
    /// 選んだフォルダと、リンクを解いた場所の両方を、組に写す元の置き場と比べる（何も作る前。code.md R11）。
    pub fn check(folder: &str, resolved: String, settings: &Value) -> Result<Self, String> {
        check_sources(folder, settings)?;
        check_sources(&resolved, settings)?;
        Ok(Self { resolved })
    }

    /// リンクを解いた場所。置き場を作る・権限を付ける・設定と出力に書くのは、どれもこの場所
    /// （サーバが、権限と印を付けた所と違うドライブの空きを測らない。code.md R37）。
    pub fn resolved(&self) -> &str {
        &self.resolved
    }
}

/// 読み返しが食い違えば、片付けの手順を返す。
pub fn judge_readback(
    default_sddl: &str,
    chosen_sddl: &str,
    created: &[String],
    sets: &str,
) -> Result<(), Vec<Cleanup>> {
    if same_acl(default_sddl, chosen_sddl) {
        Ok(())
    } else {
        Err(cleanup_steps(created, sets))
    }
}

/// 置き場の印（OS の暗号の乱数 32 文字）。
pub fn new_mark_id() -> String {
    let mut bytes = [0_u8; 16];
    OsRng.fill_bytes(&mut bytes);
    format!("{:032x}", u128::from_be_bytes(bytes))
}

/// `place.json` の中身（BOM の無い UTF-8）。
pub fn mark_json(id: &str) -> Vec<u8> {
    json!({ "id": id }).to_string().into_bytes()
}

/// 選んだ置き場の 2 つの鍵を書く（`None` は外す）。ほかの鍵は変えない。
pub fn with_chosen(settings: &Value, chosen: Option<(&str, &str)>) -> Value {
    let mut updated = settings.clone();
    if let Some(object) = updated.as_object_mut() {
        match chosen {
            Some((folder, id)) => {
                object.insert(CHOSEN_DIR_KEY.into(), folder.into());
                object.insert(CHOSEN_ID_KEY.into(), id.into());
            }
            None => {
                object.remove(CHOSEN_DIR_KEY);
                object.remove(CHOSEN_ID_KEY);
            }
        }
    }
    updated
}

/// 設定にある、選んでいるフォルダ。
pub fn previous_folder(settings: &Value) -> Option<&str> {
    settings[CHOSEN_DIR_KEY]
        .as_str()
        .filter(|folder| !folder.is_empty())
}

/// 選び終えた後の出力。`previous`・`selected` は選んだフォルダ（`None` は既定の置き場）。
pub fn result_message(
    layout: &Layout,
    previous: Option<&str>,
    selected: Option<&str>,
    same_drive: bool,
) -> String {
    let default = layout.backup_sets_dir;
    let new_place = selected.map_or_else(
        || format!("{default}（既定の置き場）"),
        |folder| chosen_sets_dir(layout, folder),
    );
    let mut lines = vec![format!("バックアップの置き場: {new_place}")];
    match previous {
        Some(folder) => {
            let path = chosen_sets_dir(layout, folder);
            lines.push(format!(
                "前に選んでいた置き場: {path}。前の置き場の組は消さず、サーバはもう触りません（片付けは docs/install.md）"
            ));
            lines.push(format!(
                "前の版で選んだ置き場をまだ閉じていなければ、1 回だけ打ってください: {}",
                close_folder_text(layout, &path)
            ));
        }
        None if selected.is_some() => lines.push(format!(
            "前の置き場: {default}（既定の置き場）。組は写さず、消しません。選んだ置き場に届かない回は、ここに取ります"
        )),
        None => {}
    }
    if same_drive {
        lines.push(SAME_DRIVE_NOTICE.into());
    }
    lines.join("\n")
}

/// 本人が管理者の PowerShell に貼る 1 行。場所は設定とサーバの控えから来る（サーバが書ける）ので、単一引用符で囲み
/// （`$` やバッククォートも字のまま）、囲みを抜けうる引用符か制御文字を含む場所と、使えない形の場所では出さない。
fn close_folder_line(layout: &Layout, path: &str) -> Option<String> {
    let path = drive_path(path).ok()?;
    let unsafe_name = path.chars().any(|c| {
        c.is_control()
            || matches!(c, '\'' | '\u{2018}'..='\u{201B}' | '"' | '\u{201C}'..='\u{201E}')
    });
    (!unsafe_name && !path.ends_with('\\')).then(|| {
        format!(
            "& {} close-folder {}",
            quoted(&format!(r"{}\ashiato-setup.exe", layout.program_dir)),
            quoted(&path)
        )
    })
}

/// 閉じる命令か、命令を出せない場所の知らせ。
fn close_folder_text(layout: &Layout, path: &str) -> String {
    close_folder_line(layout, path).unwrap_or_else(|| {
        format!(
            "「{}」は命令を出せません。この場所の名前は命令に貼らないでください。引用符などが入った名前は、変える前に docs/install.md の手順を見てください",
            path.replace(char::is_control, "?")
        )
    })
}

/// 状態の置き場の外にある、中身の入る置き場と、本人が打つ命令（issue #627）。選んでいる組の置き場・サーバの控えにある
/// 前に選んだ置き場・設定で移した原本と書庫の写し。**場所には触らない**（触るのは、本人が場所を見て打ったときだけ）。
/// `controls` は、控えがあるのに読めなければ `Err`。無ければ `None` を返す。
pub fn outside_notice(
    layout: &Layout,
    settings: &Value,
    controls: Result<Value, String>,
) -> Option<String> {
    let mut places: Vec<(&str, String)> = previous_folder(settings)
        .map(|folder| ("バックアップの置き場", chosen_sets_dir(layout, folder)))
        .into_iter()
        .collect();
    let unreadable = controls.is_err();
    let controls = controls.unwrap_or_default();
    let recorded = controls["retained"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|copy| &copy["place"])
        .chain([&controls["chosen_place_snapshot"]])
        .filter_map(Value::as_str)
        .map(|path| ("前に選んだバックアップの置き場", path.to_owned()));
    let content: Vec<String> = commands::content_directories(layout)
        .into_iter()
        .map(|(path, _)| path.to_lowercase())
        .collect();
    let moved = SOURCE_KEYS
        .iter()
        .filter_map(|(key, what)| Some((*what, settings[*key].as_str()?.to_owned())));
    for (what, path) in recorded.chain(moved) {
        let path = path.replace('/', r"\");
        let lower = path.to_lowercase();
        let closed_already = content.iter().any(|directory| {
            lower
                .strip_prefix(directory)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
        });
        let known = places
            .iter()
            .any(|(_, known)| known.to_lowercase() == lower);
        if !path.is_empty() && !closed_already && !known {
            places.push((what, path));
        }
    }
    let mut lines = Vec::new();
    for (what, path) in places {
        lines.push(format!("  {what}: {}", close_folder_text(layout, &path)));
    }
    if unreadable {
        lines.push("  前に選んだバックアップの置き場の控えを読めませんでした。覚えのある置き場があれば、同じ命令で閉じてください".into());
    }
    if lines.is_empty() {
        return None;
    }
    lines.insert(0, "状態の置き場の外にある置き場は、自動では閉じません。まだ閉じていなければ、場所を見てから、管理者の PowerShell で 1 か所につき 1 回だけ打ってください（docs/install.md）".into());
    Some(lines.join("\n"))
}

/// 組の置き場の名前（`…\ashiato-backups\sets`）か。違えば、移した原本か書庫の写しとして見る。
pub fn is_sets_path(layout: &Layout, path: &str) -> bool {
    path.to_lowercase()
        .ends_with(&chosen_sets_dir(layout, "").to_lowercase())
}

/// 移した原本か書庫の写しの置き場に、サーバが置く物か。
pub fn moved_layout(parts: &[String], directory: bool) -> bool {
    originals_layout(parts, directory) || copies_layout(parts, directory)
}

fn all_digits(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn hexadecimal(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// 書きかけの置き場（`.incoming`）と、その中のファイル。
fn incoming_layout(parts: &[&str], directory: bool) -> bool {
    match parts {
        [".incoming"] => directory,
        [".incoming", _] => !directory,
        _ => false,
    }
}

/// 原本: `<年>\<月>\<年月日>-<時分秒>_<名前>`。
fn originals_layout(parts: &[String], directory: bool) -> bool {
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    match parts[..] {
        [year] if directory && all_digits(year, 4) => true,
        [year, month] if directory => all_digits(year, 4) && all_digits(month, 2),
        [year, month, name] if !directory => {
            all_digits(year, 4)
                && all_digits(month, 2)
                && name.split_once('_').is_some_and(|(stamp, _)| {
                    stamp
                        .split_once('-')
                        .is_some_and(|(day, time)| all_digits(day, 8) && all_digits(time, 6))
                })
        }
        _ => incoming_layout(&parts, directory),
    }
}

/// 書庫の写し: `<ハッシュの頭 2 文字>\<ハッシュ>`。
fn copies_layout(parts: &[String], directory: bool) -> bool {
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    match parts[..] {
        [head] if directory && hexadecimal(head, 2) => true,
        [head, name] if !directory && hexadecimal(name, 64) => name.starts_with(head),
        _ => incoming_layout(&parts, directory),
    }
}

/// 消す口の出力に足す、選んだ置き場の場所。選んでいなければ `None`。
pub fn uninstall_notice(layout: &Layout, settings: &Value) -> Option<String> {
    previous_folder(settings).map(|folder| {
        format!(
            "選んだバックアップの置き場は {} に残しました。消す手順: docs/install.md",
            chosen_sets_dir(layout, folder)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;
    use crate::{commands, secrets};
    use serde_json::json;

    const OWNER: &str = "S-1-5-21-1-2-3-1001";
    const ADMIN: &str = "S-1-5-21-1-2-3-500";
    const SETS: &str = r"E:\keep\ashiato-backups\sets";

    fn release() -> Layout {
        Layout::release()
    }

    fn refused(folder: &str) -> String {
        match check_folder(folder, &release()) {
            Ok(accepted) => format!("通った: {accepted}"),
            Err(reason) => {
                assert!(!reason.is_empty());
                String::new()
            }
        }
    }

    #[test]
    fn st30_backupdir_refuses_network_paths_and_relative_paths() {
        for folder in [
            r"\\nas\keep",
            "//nas/keep",
            r"\\?\C:\keep",
            r"\\?\UNC\nas\keep",
            "keep",
            r"\keep",
            "E:",
            "E:keep",
            "",
            r"E:\keep\..\other",
            r"E:\keep\.\other",
            r"E:\...\other",
        ] {
            assert_eq!(refused(folder), "", "{folder}");
        }
    }

    #[test]
    fn st30_backupdir_refuses_inside_state_and_program_directories() {
        for folder in [
            r"C:\ProgramData\ashiato\keep",
            r"C:\ProgramData\ashiato",
            r"c:\programdata\ASHIATO\keep",
            "C:/ProgramData/ashiato/keep",
            r"C:\ProgramData\\ashiato\keep",
            r"C:\ProgramData\ashiato.\keep",
            r"C:\ProgramData\ashiato \keep",
            r"C:\Program Files\ashiato\keep",
            r"C:\Program Files\ashiato",
        ] {
            assert_eq!(refused(folder), "", "{folder}");
        }
        // 名前が頭から同じだけの隣のフォルダは中ではない
        for folder in [
            r"C:\ProgramData\ashiato-keep",
            r"C:\ProgramData",
            r"C:\Program Files\ashiato-dev\keep",
        ] {
            assert!(check_folder(folder, &release()).is_ok(), "{folder}");
        }
    }

    #[test]
    fn st30_backupdir_accepts_a_folder_on_another_drive() {
        let layout = release();
        assert_eq!(check_folder(r"E:\keep", &layout).as_deref(), Ok(r"E:\keep"));
        assert_eq!(check_folder("e:/keep/", &layout).as_deref(), Ok(r"e:\keep"));
        assert_eq!(check_folder(r"E:\", &layout).as_deref(), Ok(r"E:\"));
        assert_eq!(check_folder(r"C:\keep", &layout).as_deref(), Ok(r"C:\keep"));
        assert_eq!(
            check_folder(r"E:\足跡 の 控え", &layout).as_deref(),
            Ok(r"E:\足跡 の 控え")
        );
        assert_eq!(chosen_sets_dir(&layout, r"E:\keep"), SETS);
        assert_eq!(chosen_sets_dir(&layout, r"E:\"), r"E:\ashiato-backups\sets");
        assert_eq!(
            chosen_sets_dir(&Layout::development(), r"E:\keep"),
            r"E:\keep\ashiato-backups\sets-dev"
        );
        assert_eq!(
            directories_to_make(&layout, r"E:\a\keep"),
            [
                r"E:\a",
                r"E:\a\keep",
                r"E:\a\keep\ashiato-backups",
                r"E:\a\keep\ashiato-backups\sets",
            ]
        );
    }

    #[test]
    fn st30_backupdir_resolved_paths_drop_the_verbatim_prefix() {
        assert_eq!(plain_path(r"\\?\E:\keep"), r"E:\keep");
        assert_eq!(plain_path(r"\\?\UNC\nas\keep"), r"\\nas\keep");
        assert_eq!(plain_path(r"E:\keep"), r"E:\keep");
        // 解いた先がネットワークや状態の置き場なら、同じ確かめで断る
        assert_eq!(refused(&plain_path(r"\\?\UNC\nas\keep")), "");
        assert_eq!(refused(&plain_path(r"\\?\C:\ProgramData\ashiato\x")), "");
    }

    #[test]
    fn st30_backupdir_refuses_network_drives() {
        assert!(check_drive_type("Fixed\r\n").is_ok());
        assert!(check_drive_type("Removable\r\n").is_ok());
        assert!(check_drive_type("Network\r\n").is_err_and(|e| e.contains("ネットワーク")));
        // 上がった側からは割り当てたネットワークのドライブが見えない
        assert!(check_drive_type("NoRootDirectory\r\n").is_err());
        assert!(check_drive_type("").is_err());
        let command = drive_type_command(r"Z:\keep");
        assert_eq!(command.program, "powershell.exe");
        assert!(command
            .line()
            .contains(r"[System.IO.DriveInfo]::new('Z:\').DriveType"));
    }

    // Scenario: backup-dir の管理者に上がる起こし直しは 1 回だけ
    #[test]
    fn st30_backupdir_elevates_exactly_once() {
        assert_eq!(commands::elevation_count(false), 1);
        assert_eq!(commands::elevation_count(true), 0);
        let script = commands::backup_dir_elevation_command(r"C:\setup.exe", r"E:\keep");
        assert_eq!(script.matches("Start-Process").count(), 1);
        assert_eq!(script.matches("-Verb RunAs").count(), 1);
        assert!(script.contains(r#"@('"backup-dir"','"E:\keep"','"--elevated"')"#));
        // 上がった後の引数はそのまま受け付ける
        for args in [
            ["backup-dir", r"E:\keep", "--elevated"],
            ["backup-dir", "default", "--elevated"],
        ] {
            assert_eq!(commands::parse_args(&args).as_deref(), Ok("backup-dir"));
        }
        let script = commands::close_folder_elevation_command("setup.exe", SETS);
        assert!(script.contains(&format!(r#"@('"close-folder"','"{SETS}"','"--elevated"')"#)));
        // 起こし直す式でも、曲がった単一引用符で囲みを抜けない
        for quote in ['\'', '\u{2019}'] {
            let folder = format!(r"E:\a{quote}; x");
            let script = commands::close_folder_elevation_command("setup.exe", &folder);
            assert!(
                script.contains(&format!(r#"'"E:\a{quote}{quote}; x"'"#)),
                "{script}"
            );
        }
        assert!(commands::parse_args(&["close-folder", SETS, "--elevated"]).is_ok());
        assert!(commands::parse_args(&["close-folder"]).is_err());
        assert!(commands::parse_args(&["close-folder", "--elevated"]).is_err());
        assert!(commands::parse_args(&["backup-dir"]).is_err());
        assert!(commands::parse_args(&["backup-dir", "--elevated"]).is_err());
        assert!(commands::parse_args(&["backup-dir", r"E:\a", r"E:\b"]).is_err());
    }

    #[test]
    fn st30_backupdir_each_selection_makes_a_new_mark() {
        let first = new_mark_id();
        let second = new_mark_id();
        assert_ne!(first, second);
        for id in [&first, &second] {
            assert_eq!(id.len(), 32);
            assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        }
        let mark: serde_json::Value =
            serde_json::from_slice(&mark_json(&first)).unwrap_or_default();
        assert_eq!(mark, json!({"id": first}));
    }

    #[test]
    fn st30_backupdir_settings_keys_are_added_and_removed_alone() {
        let before =
            json!({"API_TOKEN": "t", "DATABASE_URL": "u", "ASHIATO_BACKUP_ROLE_PASSWORD": "p"});
        let chosen = with_chosen(&before, Some((r"E:\keep", "abc")));
        assert_eq!(chosen[CHOSEN_DIR_KEY], r"E:\keep");
        assert_eq!(chosen[CHOSEN_ID_KEY], "abc");
        assert_eq!(CHOSEN_DIR_KEY, "ASHIATO_BACKUP_CHOSEN_DIR");
        assert_eq!(CHOSEN_ID_KEY, "ASHIATO_BACKUP_CHOSEN_ID");
        assert_eq!(previous_folder(&chosen), Some(r"E:\keep"));
        assert_eq!(previous_folder(&before), None);
        let again = with_chosen(&chosen, Some((r"F:\keep", "def")));
        assert_eq!(again[CHOSEN_DIR_KEY], r"F:\keep");
        assert_eq!(again[CHOSEN_ID_KEY], "def");
        assert_eq!(with_chosen(&again, None), before);
        assert_eq!(with_chosen(&before, None), before);
    }

    #[test]
    fn st30_backupdir_rerun_keeps_the_chosen_keys() {
        let settings = with_chosen(
            &json!({"WEB_PASSWORD_VERIFIER": "old"}),
            Some((r"E:\keep", "abc")),
        );
        // 走らせ直しと更新が設定を書き換える 2 つの口
        let with_password = crate::backup_setup::with_role_password(&settings).unwrap_or_default();
        let replaced = secrets::replace_web_password_verifier(&with_password, "new");
        for updated in [&with_password, &replaced] {
            assert_eq!(updated[CHOSEN_DIR_KEY], r"E:\keep");
            assert_eq!(updated[CHOSEN_ID_KEY], "abc");
        }
        // repair が作り直す設定は 2 つの鍵を持たない
        let repaired =
            secrets::new_install_secrets().settings_json(&release(), r"C:\Users\a", "d", OWNER);
        assert!(repaired.get(CHOSEN_DIR_KEY).is_none());
        assert!(repaired.get(CHOSEN_ID_KEY).is_none());
        assert!(
            REPAIR_NOTICE.contains("backup-dir") && REPAIR_NOTICE.contains("選び直してください")
        );
    }

    #[test]
    fn st30_backupdir_acl_command_opens_only_to_the_service_and_administrators() {
        let layout = release();
        let server = commands::service_sid(layout.server_service);
        let state = commands::acl_commands(&layout, OWNER)
            .into_iter()
            .find(|c| {
                c.args.first().map(String::as_str) == Some(layout.state_dir)
                    && c.args.iter().any(|a| a == "/inheritance:r")
            })
            .map(|c| c.line())
            .unwrap_or_default();
        assert!(state.contains(&format!("*{server}:(OI)(CI)M")));
        assert!(state.contains(&format!("*{OWNER}:(OI)(CI)RX")));
        assert_eq!(state.matches("(OI)(CI)").count(), 2);
        // 組の置き場は、本人でなく管理者と SYSTEM に開け（issue #627）、親からは受け継がない
        let apply = sets_acl_command(&layout, SETS, None).line();
        assert!(apply.contains(&format!(
            "::Replace('{SETS}', [string[]]@('{server}','S-1-5-32-544','S-1-5-18'), [uint32[]]@(1245631,2032127,2032127), [uint32[]]@(3,3,3), [string[]]@('S-1-5-32-544','S-1-5-18','{server}'))"
        )));
        assert!(apply.contains("PROTECTED_DACL_SECURITY_INFORMATION"));
        // 場所の引用符は式を抜けない
        let quoted = sets_acl_command(&layout, "E:\\it's\u{2019}s", None).line();
        assert!(quoted.contains("::Replace('E:\\it''s\u{2019}\u{2019}s',"));
        assert!(describe_acl_command(SETS)
            .line()
            .contains(&format!("::Describe('{SETS}')")));
    }

    // ほかの利用者が書ける場所を管理者が触るので、確かめと書き換えは同じハンドルで行う
    #[test]
    fn st30_backupdir_acl_change_refuses_links_and_sets_made_by_others() {
        let layout = release();
        // どの書き換えも持ち主を見る。この回に作った置き場だけは、作った管理者本人の持ち物も受ける
        let existing = sets_acl_command(&layout, SETS, None).line();
        let created = sets_acl_command(&layout, SETS, Some(ADMIN)).line();
        let service = commands::service_sid(layout.server_service);
        assert!(created.contains(&format!(
            "[string[]]@('S-1-5-32-544','S-1-5-18','{service}','{ADMIN}'))"
        )));
        // リンクそのものを開き、リンクでなく、開いた先が渡した場所であることを見てから書き換える
        for required in [
            "FILE_FLAG_OPEN_REPARSE_POINT",
            "FILE_ATTRIBUTE_REPARSE_POINT",
            "GetFinalPathNameByHandle",
            // 持ち主が信じる一覧に無い置き場は断る
            "Array.IndexOf(trustedOwners, sid) < 0",
            "S-1-5-32-544",
            "S-1-5-18",
            // 持ち主は同じハンドルで管理者にする
            "OWNER_SECURITY_INFORMATION",
        ] {
            assert!(existing.contains(required), "{required}");
        }
    }

    // Scenario: ほかの利用者が持ち主の置き場は、backup-dir で選ばない
    #[test]
    fn ch45_setup_trusted_owner_rejects_untrusted_and_accepts_server_service() {
        let layout = release();
        let command = sets_acl_command(&layout, SETS, None).line();
        let service = commands::service_sid(layout.server_service);

        assert!(command.contains(&format!(
            "[string[]]@('S-1-5-32-544','S-1-5-18','{service}'))"
        )));
        assert!(command.contains("Array.IndexOf(trustedOwners, sid) < 0"));
        assert!(command.contains("OWNER_SECURITY_INFORMATION"));
    }

    #[test]
    fn ch45_setup_repair_hint_mentions_backup_settings_panel() {
        assert!(REPAIR_NOTICE.contains("画面の設定のバックアップの節"));
    }

    #[test]
    fn ch45_setup_lifecycle_commands_never_mention_controls_json() {
        let layout = release();
        let mut lines = commands::repair_cleanup_commands(&layout)
            .into_iter()
            .map(|command| command.line())
            .collect::<Vec<_>>();
        lines.extend(
            commands::uninstall_commands(&layout, std::path::Path::new(r"C:\setup.exe"))
                .into_iter()
                .map(|command| command.line()),
        );
        lines.push(commands::delayed_removal_script(
            &layout,
            std::path::Path::new(r"C:\ProgramData\ashiato\uninstall\setup.exe"),
        ));

        assert!(lines.iter().all(|line| !line.contains("controls.json")));
        assert!(lines.iter().all(|line| !line.contains("controls-dev.json")));
    }

    #[test]
    fn st30_backupdir_owner_sid_from_settings_must_look_like_a_sid() {
        assert!(is_sid(OWNER));
        assert!(is_sid("S-1-5-32-544"));
        for bad in [
            "",
            "S-1-",
            "owner",
            "S-1-5'; calc; '",
            "S-1-5-21 x",
            "S-1--5",
        ] {
            assert!(!is_sid(bad), "{bad}");
        }
    }

    fn default_sddl() -> String {
        format!("D:AI(A;OICIID;0x1301bf;;;S-1-5-80-1)(A;OICIID;0x1200a9;;;{OWNER})")
    }

    fn same_sddl() -> String {
        format!("D:PAI(A;OICI;0x1200a9;;;{OWNER})(A;OICI;0x1301bf;;;S-1-5-80-1)")
    }

    #[test]
    fn st30_backupdir_readback_compares_the_entries_with_the_default_place() {
        assert!(same_acl(&default_sddl(), &format!("{}\r\n", same_sddl())));
        for different in [
            // 親から受け継ぐ形のまま
            default_sddl(),
            // 項目が多い・少ない・権限が違う
            format!("{}(A;OICI;FA;;;WD)", same_sddl()),
            "D:PAI(A;OICI;0x1301bf;;;S-1-5-80-1)".to_owned(),
            same_sddl().replace("0x1200a9", "0x1301bf"),
            same_sddl().replace("(A;OICI;0x1200a9", "(D;OICI;0x1200a9"),
            same_sddl().replace("(A;OICI;0x1200a9", "(A;;0x1200a9"),
            // 権限を持たないファイルシステム
            "D:NO_ACCESS_CONTROL".to_owned(),
            "D:P".to_owned(),
            String::new(),
        ] {
            assert!(!same_acl(&default_sddl(), &different), "{different}");
        }
        assert!(!same_acl("", ""));
        assert!(!same_acl("D:P", "D:P"));
    }

    #[test]
    fn st30_backupdir_mismatched_readback_builds_the_cleanup_of_this_run_only() {
        let created = [r"E:\keep\ashiato-backups".to_owned(), SETS.to_owned()];
        assert_eq!(
            judge_readback(&default_sddl(), &same_sddl(), &created, SETS),
            Ok(())
        );
        let cleanup = judge_readback(&default_sddl(), "D:NO_ACCESS_CONTROL", &created, SETS)
            .expect_err("食い違えば片付ける");
        assert_eq!(
            cleanup,
            vec![
                Cleanup::RemoveFile(format!(r"{SETS}\place.json")),
                Cleanup::RemoveEmptyDirectory(SETS.to_owned()),
                Cleanup::RemoveEmptyDirectory(r"E:\keep\ashiato-backups".to_owned()),
            ]
        );
    }

    #[test]
    fn st30_backupdir_cleanup_never_removes_what_existed_before() {
        // 前からある置き場: 何も消さない（前の組と印が残る）
        assert_eq!(cleanup_steps(&[], SETS), vec![]);
        // 親だけをこの回に作った（組の置き場は後から作れなかった）
        assert_eq!(
            cleanup_steps(&[r"E:\keep\ashiato-backups".to_owned()], SETS),
            vec![Cleanup::RemoveEmptyDirectory(
                r"E:\keep\ashiato-backups".to_owned()
            )]
        );
    }

    // code.md R9: 印を書き換えた後に設定を書けなければ、前からあった置き場の印を前の中身に戻す
    #[test]
    fn st30_backupdir_failed_selection_restores_the_previous_mark() {
        let before = mark_json("0123456789abcdef0123456789abcdef");
        let mark = format!(r"{SETS}\place.json");
        assert_eq!(
            failed_mark_steps(&[], SETS, Some(&before)),
            vec![Cleanup::RestoreFile(mark.clone(), before.clone())]
        );
        // 前に印が無かった置き場: 書いた印だけを消す（組とフォルダは消さない）
        assert_eq!(
            failed_mark_steps(&[], SETS, None),
            vec![Cleanup::RemoveFile(mark)]
        );
        // この回に作った置き場は、これまでどおり作ったものだけを片付ける
        let created = [r"E:\keep\ashiato-backups".to_owned(), SETS.to_owned()];
        assert_eq!(
            failed_mark_steps(&created, SETS, None),
            cleanup_steps(&created, SETS)
        );
    }

    // code.md R19: 断るときの片付けは、印をどこまで書き換えたかで決まる
    #[test]
    fn st30_backupdir_refusal_cleans_up_by_how_far_the_mark_went() {
        let steps = |before: &MarkBefore| refused_steps(&[], SETS, before);
        let mark = format!(r"{SETS}\place.json");
        assert_eq!(steps(&MarkBefore::Untouched), vec![]);
        assert_eq!(
            steps(&MarkBefore::Absent)[0],
            Cleanup::RemoveFile(mark.clone())
        );
        let before = mark_json("0123456789abcdef0123456789abcdef");
        assert_eq!(
            steps(&MarkBefore::Was(before.clone()))[0],
            Cleanup::RestoreFile(mark, before)
        );
    }

    // code.md R19: 確かめを通らないフォルダは、置き場を用意する形（SelectedFolder）にならない
    #[test]
    fn st30_backupdir_selected_folder_checks_both_the_folder_and_its_target() {
        let settings = json!({"ASHIATO_MEDIA_DIR": r"D:\photos"});
        let check = |folder: &str, resolved: &str| {
            SelectedFolder::check(folder, resolved.to_owned(), &settings)
        };
        assert!(check(r"D:\photos\keep", r"E:\keep").is_err());
        assert!(check(r"E:\keep", r"D:\photos\keep").is_err());
        let selected = check(r"E:\link", r"E:\keep").expect("重ならない");
        // code.md R37: 設定に書くのも、権限と印を付ける場所（リンクを解いた先）
        let chosen = with_chosen(&json!({}), Some((selected.resolved(), "abc")));
        assert_eq!(previous_folder(&chosen), Some(r"E:\keep"));
    }

    // code.md R21: 無い置き場は、作るときから権限を付ける（既定の置き場と同じ 2 つの主体・受け継がない）
    #[test]
    fn st30_backupdir_new_place_is_restricted_from_the_start() {
        let layout = release();
        let line = create_sets_command(&layout, SETS).line();
        let service = commands::service_sid(layout.server_service);
        assert!(line.contains(&format!(
            r"Create('{SETS}', 'O:BAD:P(A;OICI;0x1301bf;;;{service})(A;OICI;0x1f01ff;;;S-1-5-32-544)(A;OICI;0x1f01ff;;;S-1-5-18)')"
        )));
    }

    // code.md R21: 前からある置き場は、選び終えた跡（同じ権限・前の印）か、同じ権限で空のときだけ使う
    #[test]
    fn st30_backupdir_existing_place_needs_the_same_acl_and_a_previous_mark() {
        let default = "D:AI(A;OICIID;0x1301bf;;;S-1-5-80-1)(A;OICIID;0x1200a9;;;S-1-5-21-1)";
        let own = "D:P(A;OICI;0x1200a9;;;S-1-5-21-1)(A;OICI;0x1301bf;;;S-1-5-80-1)";
        assert!(check_existing_acl(default, own).is_ok());
        for loose in [
            "D:(A;OICI;0x1200a9;;;S-1-5-21-1)(A;OICI;0x1301bf;;;S-1-5-80-1)",
            "D:AI(A;OICIID;FA;;;BA)(A;OICIID;0x1301bf;;;AU)",
            "D:P(A;OICI;0x1200a9;;;S-1-5-21-1)(A;OICI;0x1301bf;;;S-1-5-80-1)(A;;FA;;;AU)",
            "",
        ] {
            assert!(check_existing_acl(default, loose).is_err(), "{loose}");
        }

        let contents = |empty, has_mark| PlaceContents { empty, has_mark };
        assert!(check_contents(true, contents(true, false)).is_ok());
        assert!(check_contents(true, contents(false, false)).is_err());
        assert!(check_contents(true, contents(false, true)).is_err());
        assert!(check_contents(false, contents(true, false)).is_ok());
        assert!(check_contents(false, contents(false, true)).is_ok());
        assert!(check_contents(false, contents(false, false)).is_err());
    }

    // code.md R11: 組の置き場が、組に写す元（原本・書庫の写し）の置き場と重なるフォルダは選ばせない
    #[test]
    fn st30_backupdir_refuses_folders_overlapping_the_sources() {
        let settings = json!({
            "ASHIATO_MEDIA_DIR": r"D:\photos",
            "ASHIATO_ARCHIVE_COPY_DIR": "F:/copies/ashiato-backups/x",
        });
        for folder in [
            r"D:\photos",
            r"D:\photos\keep",
            r"d:\PHOTOS\keep",
            r"F:\copies",
        ] {
            assert!(check_sources(folder, &settings).is_err(), "{folder}");
        }
        // 元の置き場の隣・親（組の置き場 `<フォルダ>\ashiato-backups` は元の置き場の外）は選べる
        for folder in [r"D:\", r"D:\photos-keep", r"E:\keep", r"F:\"] {
            assert!(check_sources(folder, &settings).is_ok(), "{folder}");
        }
        // 設定に鍵が無ければ（既定の状態の置き場の中。check_folder が断る）何も断らない
        assert!(check_sources(r"D:\photos", &json!({})).is_ok());
    }

    #[test]
    fn st30_backupdir_builds_no_command_that_copies_moves_or_deletes_sets() {
        let layout = release();
        let all = [
            sets_acl_command(&layout, SETS, None),
            describe_acl_command(SETS),
            drive_type_command(r"E:\keep"),
        ];
        for command in all {
            let line = command.line().to_lowercase();
            for forbidden in [
                "robocopy",
                "xcopy",
                "copy-item",
                "move-item",
                "remove-item",
                "rename-item",
                "rmdir",
                "del /",
                "directory]::delete",
                "file]::delete",
                "::move(",
            ] {
                assert!(!line.contains(forbidden), "{forbidden}");
            }
        }
    }

    #[test]
    fn st30_backupdir_same_drive_is_judged_by_the_drive_letter() {
        assert!(same_drive(r"C:\ProgramData\ashiato", r"c:\keep"));
        assert!(!same_drive(r"C:\ProgramData\ashiato", r"E:\keep"));
        let message = result_message(&release(), None, Some(r"C:\keep"), true);
        assert!(message.contains("同じドライブです。ドライブの故障は守りません"));
        let message = result_message(&release(), None, Some(r"E:\keep"), false);
        assert!(!message.contains("同じドライブ"));
    }

    #[test]
    fn st30_backupdir_message_names_the_new_and_previous_places() {
        let layout = release();
        let first = result_message(&layout, None, Some(r"E:\keep"), false);
        assert!(first.contains(SETS));
        assert!(first.contains(layout.backup_sets_dir));
        assert!(first.contains("消しません"));
        let moved = result_message(&layout, Some(r"E:\keep"), Some(r"F:\keep"), false);
        assert!(moved.contains(SETS));
        assert!(moved.contains(r"F:\keep\ashiato-backups\sets"));
        assert!(moved.contains("前の置き場の組は消さず、サーバはもう触りません"));
        let quote = result_message(&layout, Some(r"E:\a'b"), Some(r"F:\keep"), false);
        assert!(quote.contains("命令を出せません"), "{quote}");
        let back = result_message(&layout, Some(r"E:\keep"), None, false);
        assert!(back.contains(layout.backup_sets_dir));
        assert!(back.contains(SETS));
        assert!(back.contains("前の置き場の組は消さず、サーバはもう触りません"));
    }

    // issue #627: 別のドライブの置き場は触らず、本人が打つ命令を出す。使えない形の記録では落ちず、そのまま貼らせない
    #[test]
    fn h627_outside_notice_gives_one_command_for_each_place() {
        let layout = release();
        let settings = with_chosen(
            &json!({
                "ASHIATO_MEDIA_DIR": "D:/photos",
                "ASHIATO_ARCHIVE_COPY_DIR": r"c:\programdata\ashiato\archive-copies",
            }),
            Some((r"E:\keep", "abc")),
        );
        let controls = json!({
            "retained": [
                {"place": r"F:\ashiato-backups\sets", "repository": ""},
                {"place": r"e:\KEEP\ashiato-backups\sets", "repository": ""},
                {"place": "", "repository": "x"},
            ],
            "chosen_place_snapshot": r"G:\ashiato-backups\sets",
        });
        let notice = outside_notice(&layout, &settings, Ok(controls)).unwrap_or_default();
        let line = |path: &str| {
            format!(r"& 'C:\Program Files\ashiato\ashiato-setup.exe' close-folder '{path}'")
        };
        for path in [
            SETS,
            r"F:\ashiato-backups\sets",
            r"G:\ashiato-backups\sets",
            r"D:\photos",
        ] {
            assert_eq!(notice.matches(&line(path)).count(), 1, "{path}\n{notice}");
        }
        assert_eq!(notice.lines().count(), 5, "{notice}");

        for broken in [
            "あ",
            r"あ\ashiato-backups\sets",
            "E",
            r"\\nas\share\ashiato-backups\sets",
            r"\\?\E:\keep",
            r"keep\sets",
            r"E:\",
            "E:\\a'; x",
            "E:\\a\u{2018}; x",
            "E:\\a\u{2019}; x",
            "E:\\a\u{201B}; x",
            "E:\\a\"; x",
            "E:\\a\nb",
        ] {
            let controls = json!({"retained": [{"place": broken}]});
            let notice = outside_notice(&layout, &json!({}), Ok(controls)).unwrap_or_default();
            assert!(notice.contains("命令を出せません"), "{broken}: {notice}");
            assert!(!notice.contains("close-folder"), "{broken}: {notice}");
        }
        // 引用符でない字は、囲んだ中で字のまま
        let controls = json!({"retained": [{"place": r"E:\R&D・$(x)`"}]});
        let notice = outside_notice(&layout, &json!({}), Ok(controls)).unwrap_or_default();
        assert!(notice.contains(&line(r"E:\R&D・$(x)`")), "{notice}");
        assert_eq!(outside_notice(&layout, &json!({}), Ok(Value::Null)), None);
        let unreadable = outside_notice(&layout, &json!({}), Err("x".into()));
        assert!(unreadable.unwrap_or_default().contains("控えを読めません"));
    }

    // issue #627: 移した先は、サーバの置いた名前だけのときに閉じる。写真を年ごとに分けたフォルダは当たらない
    #[test]
    fn h627_moved_places_accept_only_what_the_server_puts_there() {
        assert!(is_sets_path(&release(), SETS));
        assert!(!is_sets_path(&release(), r"E:\keep\sets"));
        let fits = |layout: fn(&[String], bool) -> bool, path: &str, directory: bool| {
            let parts: Vec<_> = path.split('/').map(str::to_owned).collect();
            layout(&parts, directory)
        };
        for (path, directory, wanted) in [
            ("2026", true, true),
            ("2026/01", true, true),
            ("2026/01/20260101-120000_a.jpg", false, true),
            (".incoming/x.part", false, true),
            ("2026/01/IMG_0001.jpg", false, false),
            ("2026/家族", true, false),
            ("2026", false, false),
            ("desktop.ini", false, false),
        ] {
            assert_eq!(fits(originals_layout, path, directory), wanted, "{path}");
        }
        let hash = "0a".repeat(32);
        assert!(fits(copies_layout, "0a", true));
        assert!(fits(copies_layout, &format!("0a/{hash}"), false));
        assert!(!fits(copies_layout, &format!("0b/{hash}"), false));
        assert!(!fits(copies_layout, "0a/memo.txt", false));
        assert!(!fits(copies_layout, "family", true));
    }

    #[test]
    fn st30_backupdir_uninstall_names_the_chosen_place() {
        let layout = release();
        let settings = with_chosen(&json!({}), Some((r"E:\keep", "abc")));
        let notice = uninstall_notice(&layout, &settings).unwrap_or_default();
        assert!(notice.contains(SETS) && notice.contains("残しました"));
        assert!(!notice.contains("abc"));
        assert_eq!(uninstall_notice(&layout, &json!({})), None);
    }

    #[test]
    fn st30_backupdir_output_never_carries_passwords_or_the_mark() {
        let layout = release();
        let id = new_mark_id();
        let password = secrets::new_role_password();
        let settings = with_chosen(
            &json!({"ASHIATO_BACKUP_ROLE_PASSWORD": password}),
            Some((r"E:\keep", &id)),
        );
        let output = [
            result_message(&layout, previous_folder(&settings), Some(r"E:\keep"), false),
            uninstall_notice(&layout, &settings).unwrap_or_default(),
            REPAIR_NOTICE.to_owned(),
            sets_acl_command(&layout, SETS, None).line(),
            describe_acl_command(SETS).line(),
        ]
        .join("\n");
        assert!(!output.contains(&id));
        assert!(!output.contains(&password));
    }
}
