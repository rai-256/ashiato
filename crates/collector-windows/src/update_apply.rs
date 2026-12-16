//! PC 収集アプリの版別入れ替え。旧プロセスを止めてから新プロセスを確認し、失敗時は戻す。

use anyhow::{Context as _, Result};
use ashiato_build_stamp::Channel;
use ashiato_update_check::{select_asset, select_label_signature_asset, Component};
use chrono::{DateTime, SubsecRound as _, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const HANDOFF: &str = "update-handoff.json";
const HANDOFF_ACK: &str = "update-handoff.ack.json";
const ALIVE: &str = "update-alive.json";
const OFFICIAL_EXECUTABLE_NAME: &str = "ashiato-collector-windows.exe";
const DEV_EXECUTABLE_NAME: &str = "ashiato-collector-dev.exe";
const WAIT_FOR_ALIVE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct UpdateLayout {
    pub state_dir: PathBuf,
}

impl UpdateLayout {
    pub fn new(state_dir: &Path) -> Self {
        Self {
            state_dir: state_dir.to_owned(),
        }
    }
    pub fn versions_dir(&self) -> PathBuf {
        self.state_dir.join("versions")
    }
    pub fn version_dir(&self, version: &str) -> PathBuf {
        self.versions_dir().join(version)
    }
    fn handoff_path(&self) -> PathBuf {
        self.state_dir.join(HANDOFF)
    }
    pub fn ack_path(&self) -> PathBuf {
        self.state_dir.join(HANDOFF_ACK)
    }
    fn alive_path(&self) -> PathBuf {
        self.state_dir.join(ALIVE)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Handoff {
    version: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Alive {
    pub(crate) version: String,
    pub(crate) at: chrono::DateTime<Utc>,
    /// `collector.lock` を持つプロセスが書いたか（CH37 D1）。前の版の印には無いので `false` に読む。
    #[serde(default)]
    pub(crate) lock: bool,
}

/// 自分の版。生存印と更新の窓が読む。試験の組み立てだけ `ASHIATO_COLLECTOR_TEST_VERSION` で替えられる
/// （同じ試験の実行ファイルを 2 つの版として入れ替えの試験に使う。CH37 D14）。
pub fn own_version() -> String {
    #[cfg(ashiato_test_build)]
    if let Ok(version) = std::env::var("ASHIATO_COLLECTOR_TEST_VERSION") {
        return version;
    }
    env!("ASHIATO_VERSION").to_owned()
}

pub fn is_newer_version(candidate: &str, installed: &str) -> bool {
    ashiato_update_check::update_available(installed, Some(candidate)).unwrap_or(false)
}

/// 生存印を読む。無い・壊れていれば `None`（起動の判定が使う。CH37 D9）。
pub(crate) fn read_alive(state_dir: &Path) -> Option<Alive> {
    let bytes = std::fs::read(UpdateLayout::new(state_dir).alive_path()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// 新しいプロセスが収集の初期化を終えた後に呼び出す生存信号。
/// `lock` に `collector.lock` を持つ `File` を渡すと欄 `lock: true` で書く（CH37 D1）。
pub fn write_alive(state_dir: &Path, version: &str, lock: Option<&std::fs::File>) -> Result<()> {
    #[cfg(ashiato_test_build)]
    if std::env::var_os("ASHIATO_COLLECTOR_TEST_UPDATE_NO_ALIVE").is_some() {
        return Ok(());
    }
    let layout = UpdateLayout::new(state_dir);
    crate::fsutil::atomic_write(
        &layout.alive_path(),
        &serde_json::to_vec(&Alive {
            version: version.to_owned(),
            at: Utc::now(),
            lock: lock.is_some(),
        })?,
    )?;
    Ok(())
}

/// 動いている版が handoff を一度だけ受け取り、更新窓へ停止の応答を返す。
pub fn take_handoff(state_dir: &Path) -> Result<bool> {
    let layout = UpdateLayout::new(state_dir);
    let bytes = match std::fs::read(layout.handoff_path()) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let _: Handoff = serde_json::from_slice(&bytes).context("更新の停止印が読めない")?;
    std::fs::remove_file(layout.handoff_path()).context("更新の停止印を消せない")?;
    // ack は収集側が rt.stop()（flush・停止印の保存）を完了した後に書く。
    // ここで先に書くと、更新窓が新しい版を起こして旧版と同時に記録できる。
    Ok(true)
}

/// 収集側の停止処理が終わったことを更新窓へ知らせる。
pub fn acknowledge_handoff(state_dir: &Path) -> Result<()> {
    let layout = UpdateLayout::new(state_dir);
    crate::fsutil::atomic_write(&layout.ack_path(), br#"{}"#)?;
    Ok(())
}

pub fn run_update<R: BufRead, W: Write>(
    cfg: &crate::config::Config,
    channel: Channel,
    input: &mut R,
    output: &mut W,
) -> Result<()> {
    let result = run_update_inner(cfg, channel, input, output);
    match &result {
        Ok(()) => writeln!(output, "Enter で閉じます")?,
        Err(error) => writeln!(output, "入れられませんでした: {error}\nEnter で閉じます")?,
    }
    output.flush()?;
    let mut ignored = String::new();
    let _ = input.read_line(&mut ignored);
    result
}

fn run_update_inner<R: BufRead, W: Write>(
    cfg: &crate::config::Config,
    channel: Channel,
    input: &mut R,
    output: &mut W,
) -> Result<()> {
    let layout = UpdateLayout::new(&cfg.state_dir);
    let installed_version = own_version();
    let installed = installed_version.as_str();
    let state = crate::update_check::UpdateChecker::new(&cfg.state_dir).state()?;
    let Some(latest) = state
        .latest
        .as_deref()
        .filter(|v| is_newer_version(v, installed))
    else {
        writeln!(output, "入っている版が最新です")?;
        return Ok(());
    };
    writeln!(
        output,
        "入っている版 {installed} / 新しい版 {latest} / 入れ替えますか [y/N]"
    )?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    if answer.trim() != "y" {
        return Ok(());
    }

    writeln!(output, "配布物を落としています")?;
    output.flush()?;

    let releases = crate::update_check::fetch_releases(&cfg.state_dir)
        .map_err(|e| anyhow::anyhow!("版の一覧を取り直せない: {e:?}"))?;
    let release = releases
        .iter()
        .find(|r| r.assets.iter().any(|a| a.name.contains(latest)))
        .context("新しい版が一覧に無い")?;
    let asset =
        select_asset(Component::CollectorWindows, release).context("指紋のある PC 配布物が無い")?;
    let bytes = crate::update_check::download_asset(
        asset.browser_download_url.as_deref().unwrap_or_default(),
    )
    .map_err(|e| anyhow::anyhow!("配布物を落とせない: {e:?}"))?;
    verify_digest(
        &bytes,
        asset.digest.as_deref().context("配布物の指紋が無い")?,
    )?;
    // 正式版は署名ファイルが要る（入れ替えた後の起動の守りが確かめる）。開発版は起動の守りが確かめないので
    // 署名ファイルを求めない（夜ごとの開発版の公開リリースには署名ファイルが無い。review/code.md R14）
    let signature = match select_label_signature_asset(release, latest) {
        Some(signature_asset) => Some(
            crate::update_check::download_asset(
                signature_asset
                    .browser_download_url
                    .as_deref()
                    .unwrap_or_default(),
            )
            .map_err(|e| anyhow::anyhow!("署名ファイルを落とせない: {e:?}"))?,
        ),
        None if channel == Channel::Official => {
            writeln!(
                output,
                "署名ファイル {latest} が公開リリースに無いため、入れ替えません"
            )?;
            return Ok(());
        }
        None => None,
    };
    let staged = layout.version_dir(latest);
    extract_zip(&bytes, &staged)?;
    // 署名ファイルが合うかは、新しい版が自分の起動の守りで決める（今動いている版の鍵では確かめない。
    // 鍵を替えた後の版へも入れ替えられる。合わなければ新しい版は動き出さず、前の版へ戻す。spec・D7）
    if let Some(signature) = signature {
        std::fs::write(
            staged.join(format!("ashiato-label-{latest}-build.sig")),
            signature,
        )?;
    }
    let executable = update_executable(&staged, channel)?;
    // A collector that is not running cannot consume a handoff.  Its live
    // marker is refreshed while it runs, so a stale marker from a closed or
    // crashed process must not make an update wait for an acknowledgement.
    if request_handoff_if_running(&layout, latest)? {
        wait_for_ack(&layout, WAIT_FOR_ALIVE)?;
    }
    writeln!(output, "配布物を照らしています")?;
    writeln!(output, "新しい版の起動を待っています")?;
    output.flush()?;
    let spawned_at = Utc::now();
    let mut child = spawn_staged_collector(&staged, cfg, channel)?;
    if wait_for_alive(&layout, latest, alive_timeout(), spawned_at)? {
        crate::autostart::rewrite_existing_for_setup(&executable, channel)?;
        remove_old_versions(&layout, latest)?;
        writeln!(output, "{latest} に入れ替えました")?;
    } else {
        let _ = child.kill();
        let _ = spawn_previous_collector(cfg)?;
        writeln!(
            output,
            "新しい版 {latest} が動き出さなかったので、{installed} に戻しました"
        )?;
        #[cfg(windows)]
        if let Ok(toaster) = crate::toast::WindowsToaster::register(channel) {
            let _ = crate::update_check::Toaster::show_update(
                &toaster,
                &crate::update_check::toast_xml(
                    "更新を戻しました",
                    &format!("新しい版 {latest} が動き出しませんでした"),
                ),
                crate::toast::UPDATE_ROLLBACK_TAG,
            );
        }
    }
    Ok(())
}

fn verify_digest(bytes: &[u8], digest: &str) -> Result<()> {
    let expected = digest
        .strip_prefix("sha256:")
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("配布物の指紋が不正")?;
    let actual = Sha256::digest(bytes);
    let actual_hex = format!("{actual:x}");
    anyhow::ensure!(
        actual_hex.eq_ignore_ascii_case(expected),
        "配布物の指紋が合わない"
    );
    Ok(())
}

fn extract_zip(bytes: &[u8], destination: &Path) -> Result<()> {
    let reader = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).context("配布物を zip として開けない")?;
    std::fs::create_dir_all(destination)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().context("zip の道が不正")?.into_owned();
        let path = enclosed_zip_path(&name).context("zip の道が不正")?;
        let path = destination.join(path);
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
        } else {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut file = std::fs::File::create(&path)?;
            std::io::copy(&mut entry, &mut file)?;
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                std::fs::set_permissions(
                    &path,
                    std::os::unix::fs::PermissionsExt::from_mode(mode),
                )?;
            }
        }
    }
    Ok(())
}

fn enclosed_zip_path(name: &str) -> Option<PathBuf> {
    if name.contains('\0') {
        return None;
    }
    let path = PathBuf::from(name);
    let mut depth = 0usize;
    for component in path.components() {
        match component {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => return None,
            std::path::Component::ParentDir => depth = depth.checked_sub(1)?,
            std::path::Component::Normal(_) => depth += 1,
            std::path::Component::CurDir => (),
        }
    }
    Some(path)
}

pub fn update_executable(staged: &Path, channel: Channel) -> Result<PathBuf> {
    let name = match channel {
        Channel::Official => OFFICIAL_EXECUTABLE_NAME,
        Channel::Dev => DEV_EXECUTABLE_NAME,
    };
    let path = staged.join(name);
    anyhow::ensure!(path.is_file(), "版ごとの置き場に実行ファイルが無い");
    Ok(path)
}

fn wait_for_ack(layout: &UpdateLayout, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if layout.ack_path().is_file() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(layout.handoff_path());
    anyhow::bail!("前の版が停止しない")
}

/// 新しい版の生存印を待つ。`since`（新しい版を起こす直前の時刻）より前に書かれた生存印は数えない ——
/// 落ちた収集の生存印を残すようになった（D6）ので、前に試した同じ版の古い印で「動き出した」と読まない（review/code.md R21）。
/// 比べるのは秒まで（生存印の時刻を秒までしか書かない書き手が、起こした同じ秒のうちに書いた印を落とさない）。
pub fn wait_for_alive(
    layout: &UpdateLayout,
    version: &str,
    timeout: Duration,
    since: DateTime<Utc>,
) -> Result<bool> {
    let since = since.trunc_subsecs(0);
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(bytes) = std::fs::read(layout.alive_path()) {
            if let Ok(alive) = serde_json::from_slice::<Alive>(&bytes) {
                if alive.version == version
                    && alive.at >= since
                    && Utc::now()
                        .signed_duration_since(alive.at)
                        .num_seconds()
                        .abs()
                        <= 60
                {
                    return Ok(true);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(false)
}

/// 収集アプリが動いていれば、生存印を消して止まるよう頼む（頼んだら `true`）。動いていなければ生存印を残す ——
/// 落ちた後の印を残し、新しい版を起こした後の生存印だけを数える（CH37 D6・review/code.md R21）。
fn request_handoff_if_running(layout: &UpdateLayout, latest: &str) -> Result<bool> {
    let running = collector_is_running(layout);
    let _ = std::fs::remove_file(layout.ack_path());
    if !running {
        return Ok(false);
    }
    let _ = std::fs::remove_file(layout.alive_path());
    crate::fsutil::atomic_write(
        &layout.handoff_path(),
        &serde_json::to_vec(&Handoff {
            version: latest.to_owned(),
        })?,
    )?;
    Ok(true)
}

/// `collector.lock` にロックを掛けてみて取れなければ、収集アプリは動いている（取れたらすぐ手放す。CH37 D6）。
/// ロックを持つ版の生存印（`lock: true`）の時刻では決めない。ロックを持たない前の版の生存印が
/// 120 秒より新しければ、その版が動いているとみなして止まるよう頼む（起動の判定 D9 の 1 つ目と同じ。review/code.md R14）。
fn collector_is_running(layout: &UpdateLayout) -> bool {
    let state_dir = &layout.state_dir;
    // 取れたファイルはここで手放す。置き場を開けないときは動いているとみなさない（頼む相手がいない）が、
    // 黙らずにログに 1 行残す（review/code.md R40）
    match crate::launch::try_acquire_lock(state_dir) {
        Ok(None) => return true,
        Ok(Some(_released)) => {}
        Err(_) => tracing::warn!(
            "{}",
            crate::telemetry::line("update_lock_unreadable", None, None, None)
        ),
    }
    read_alive(state_dir).is_some_and(|a| {
        !a.lock
            && Utc::now()
                .signed_duration_since(a.at)
                .num_seconds()
                .unsigned_abs()
                < crate::launch::PREVIOUS_ALIVE_FRESH.as_secs()
    })
}

#[allow(clippy::needless_borrow)]
fn spawn_staged_collector(
    staged: &Path,
    cfg: &crate::config::Config,
    channel: Channel,
) -> Result<Child> {
    let mut command = Command::new(update_executable(&staged, channel)?);
    command
        .args(["--collect", "--update"])
        .env("ASHIATO_STATE_DIR", &cfg.launch_state_dir)
        .env("ASHIATO_DEVICE_ID", &cfg.launch_device_id);
    // 試験の組み立てだけ: 同じ試験の実行ファイルを入れ替え先の版として起こすので、その版を名乗らせる（D14）
    #[cfg(ashiato_test_build)]
    if std::env::var_os("ASHIATO_COLLECTOR_TEST_VERSION").is_some() {
        if let Some(version) = staged.file_name() {
            command.env("ASHIATO_COLLECTOR_TEST_VERSION", version);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command.spawn().context("収集アプリを起こせない")
}

/// 新しい版の生存信号を待つ長さ（D17（仮）の 60 秒）。試験の組み立てだけ
/// `ASHIATO_COLLECTOR_TEST_UPDATE_ALIVE_WAIT_MS` で縮められる（戻しの経路を試験で通す。review/code.md R60）。
fn alive_timeout() -> Duration {
    #[cfg(ashiato_test_build)]
    if let Some(ms) = std::env::var("ASHIATO_COLLECTOR_TEST_UPDATE_ALIVE_WAIT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
    {
        return Duration::from_millis(ms);
    }
    WAIT_FOR_ALIVE
}

/// 戻すときに起こし直す前の版。本番は自分自身（窓を開いた前の版の実行ファイル）。試験の組み立てだけ
/// `ASHIATO_COLLECTOR_TEST_PREVIOUS_EXE` で替えられる（試験の実行ファイルを起こし直さないため）。
fn previous_executable() -> Result<PathBuf> {
    #[cfg(ashiato_test_build)]
    if let Some(path) = std::env::var_os("ASHIATO_COLLECTOR_TEST_PREVIOUS_EXE") {
        return Ok(PathBuf::from(path));
    }
    Ok(std::env::current_exe()?)
}

fn spawn_previous_collector(cfg: &crate::config::Config) -> Result<Child> {
    let mut command = Command::new(previous_executable()?);
    command
        .args(["--collect", "--update"])
        .env("ASHIATO_STATE_DIR", &cfg.launch_state_dir)
        .env("ASHIATO_DEVICE_ID", &cfg.launch_device_id);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command.spawn().context("前の版を起こせない")
}

fn remove_old_versions(layout: &UpdateLayout, current: &str) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(layout.versions_dir()) else {
        return Ok(());
    };
    let mut previous = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name != current
            && entry.path().is_dir()
            && previous
                .as_deref()
                .is_none_or(|known| is_newer_version(&name, known))
        {
            previous = Some(name);
        }
    }
    let Ok(entries) = std::fs::read_dir(layout.versions_dir()) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name != current && previous.as_deref() != Some(name.as_str()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    #![cfg_attr(windows, allow(dead_code))]
    use super::*;

    // CH24-FIXTURE-BEGIN
    const CH24_EXTRACT_NAMES: [&str; 12] = [
        "/etc/passwd",
        "C:\\x",
        "\\x",
        "a:b",
        "../x",
        "..\\x",
        "NUL",
        "a.",
        "ashiato-collector.exe",
        "sub/a.txt",
        "a\\..\\..\\x",
        "ab:c",
    ];
    const CH24_EXTRACT_EXPECTED_UNIX: [bool; 12] = [
        false, true, true, true, false, true, true, true, true, true, true, true,
    ];
    #[cfg(windows)]
    const CH24_EXTRACT_EXPECTED_WINDOWS: [bool; 12] = [
        false, false, false, false, false, false, true, true, true, true, false, true,
    ];
    const CH24_EXTRACT_ZIPS_B64: [&str; 12] = [
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAALAAAAL2V0Yy9wYXNzd2R4UEsBAhQDFAAAAAAATbt0XYMW3IwBAAAAAQAAAAsAAAAAAAAAAAAAAIABAAAAAC9ldGMvcGFzc3dkUEsFBgAAAAABAAEAOQAAACoAAAAAAA==",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAEAAAAQzpceHhQSwECFAMUAAAAAABNu3RdgxbcjAEAAAABAAAABAAAAAAAAAAAAAAAgAEAAAAAQzpceFBLBQYAAAAAAQABADIAAAAjAAAAAAA=",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAACAAAAXHh4UEsBAhQDFAAAAAAATbt0XYMW3IwBAAAAAQAAAAIAAAAAAAAAAAAAAIABAAAAAFx4UEsFBgAAAAABAAEAMAAAACEAAAAAAA==",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAADAAAAYTpieFBLAQIUAxQAAAAAAE27dF2DFtyMAQAAAAEAAAADAAAAAAAAAAAAAACAAQAAAABhOmJQSwUGAAAAAAEAAQAxAAAAIgAAAAAA",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAEAAAALi4veHhQSwECFAMUAAAAAABNu3RdgxbcjAEAAAABAAAABAAAAAAAAAAAAAAAgAEAAAAALi4veFBLBQYAAAAAAQABADIAAAAjAAAAAAA=",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAEAAAALi5ceHhQSwECFAMUAAAAAABNu3RdgxbcjAEAAAABAAAABAAAAAAAAAAAAAAAgAEAAAAALi5ceFBLBQYAAAAAAQABADIAAAAjAAAAAAA=",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAADAAAATlVMeFBLAQIUAxQAAAAAAE27dF2DFtyMAQAAAAEAAAADAAAAAAAAAAAAAACAAQAAAABOVUxQSwUGAAAAAAEAAQAxAAAAIgAAAAAA",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAACAAAAYS54UEsBAhQDFAAAAAAATbt0XYMW3IwBAAAAAQAAAAIAAAAAAAAAAAAAAIABAAAAAGEuUEsFBgAAAAABAAEAMAAAACEAAAAAAA==",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAVAAAAYXNoaWF0by1jb2xsZWN0b3IuZXhleFBLAQIUAxQAAAAAAE27dF2DFtyMAQAAAAEAAAAVAAAAAAAAAAAAAACAAQAAAABhc2hpYXRvLWNvbGxlY3Rvci5leGVQSwUGAAAAAAEAAQBDAAAANAAAAAAA",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAJAAAAc3ViL2EudHh0eFBLAQIUAxQAAAAAAE27dF2DFtyMAQAAAAEAAAAJAAAAAAAAAAAAAACAAQAAAABzdWIvYS50eHRQSwUGAAAAAAEAAQA3AAAAKAAAAAAA",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAJAAAAYVwuLlwuLlx4eFBLAQIUAxQAAAAAAE27dF2DFtyMAQAAAAEAAAAJAAAAAAAAAAAAAACAAQAAAABhXC4uXC4uXHhQSwUGAAAAAAEAAQA3AAAAKAAAAAAA",
        "UEsDBBQAAAAAAE27dF2DFtyMAQAAAAEAAAAEAAAAYWI6Y3hQSwECFAMUAAAAAABNu3RdgxbcjAEAAAABAAAABAAAAAAAAAAAAAAAgAEAAAAAYWI6Y1BLBQYAAAAAAQABADIAAAAjAAAAAAA=",
    ];
    const CH24_INFO_ZIP_B64: &str = "UEsDBAoAAAAAAE27dF3R7b4NEQAAABEAAAAVABwAYXNoaWF0by1jb2xsZWN0b3IuZXhlVVQJAAOSWABrklgAa3V4CwABBOkDAAAE6QMAAGluZm8temlwIGZpeHR1cmUKUEsBAh4DCgAAAAAATbt0XdHtvg0RAAAAEQAAABUAGAAAAAAAAQAAALSBAAAAAGFzaGlhdG8tY29sbGVjdG9yLmV4ZVVUBQADklgAa3V4CwABBOkDAAAE6QMAAFBLBQYAAAAAAQABAFsAAABgAAAAAAA=";
    // CH24-FIXTURE-END

    fn ch24_b64(s: &str) -> Vec<u8> {
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = Vec::new();
        let mut buf = 0u32;
        let mut bits = 0;
        for c in s.bytes().filter(|c| *c != b'=') {
            let value = alphabet.iter().position(|a| *a == c).unwrap() as u32;
            buf = (buf << 6) | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buf >> bits) as u8);
                buf &= (1 << bits) - 1;
            }
        }
        out
    }

    #[test]
    fn ch24_extract_zip_name_rules() {
        #[cfg(not(windows))]
        let expected = CH24_EXTRACT_EXPECTED_UNIX;
        #[cfg(windows)]
        let expected = CH24_EXTRACT_EXPECTED_WINDOWS;
        for ((name, fixture), expected) in CH24_EXTRACT_NAMES
            .iter()
            .zip(CH24_EXTRACT_ZIPS_B64)
            .zip(expected)
        {
            let dir = tempfile::tempdir().unwrap();
            assert_eq!(enclosed_zip_path(name).is_some(), expected, "{name}");
            let result = extract_zip(&ch24_b64(fixture), dir.path());
            if expected {
                result.unwrap();
            } else {
                assert!(
                    format!("{:#}", result.unwrap_err()).contains("zip の道が不正"),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn ch24_extract_zip_reads_info_zip() {
        let dir = tempfile::tempdir().unwrap();
        extract_zip(&ch24_b64(CH24_INFO_ZIP_B64), dir.path()).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("ashiato-collector.exe")).unwrap(),
            b"info-zip fixture\n"
        );
    }
    #[test]
    fn st58_update_digest_rejects_missing_or_wrong_fingerprint() {
        assert!(verify_digest(b"x", "sha256:00").is_err());
        assert!(verify_digest(
            b"x",
            "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        )
        .is_err());
    }

    #[test]
    fn st58_update_timeout_removes_stale_handoff() {
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        std::fs::write(layout.handoff_path(), br#"{"version":"0.5.0"}"#).unwrap();
        assert!(wait_for_ack(&layout, Duration::ZERO).is_err());
        assert!(!layout.handoff_path().exists());
    }

    #[test]
    fn st58_update_stale_alive_marker_does_not_require_a_handoff() {
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        std::fs::write(
            layout.alive_path(),
            serde_json::to_vec(&Alive {
                version: "0.4.0".into(),
                at: Utc::now() - chrono::Duration::minutes(3),
                lock: false,
            })
            .unwrap(),
        )
        .unwrap();
        assert!(!collector_is_running(&layout));
    }

    #[test]
    fn ch37_update_running_is_decided_by_the_lock_not_the_alive_marker() {
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        // ロックを持つ版の印は新しくても、ロックが取れれば動いていない（落ちた後の印）
        let lock = crate::launch::try_acquire_lock(dir.path())
            .unwrap()
            .unwrap();
        write_alive(dir.path(), "0.4.0", Some(&lock)).unwrap();
        drop(lock);
        assert!(!collector_is_running(&layout));
        // 印が無くても、ロックを持つ者がいれば動いている
        std::fs::remove_file(layout.alive_path()).unwrap();
        let held = crate::launch::try_acquire_lock(dir.path())
            .unwrap()
            .unwrap();
        assert!(collector_is_running(&layout));
        drop(held);
        assert!(!collector_is_running(&layout));
    }

    #[test]
    fn ch37_update_keeps_the_alive_marker_when_the_collector_is_not_running() {
        // 動いていないときは生存印を消さず、頼みも書かない。動いていれば消して頼む（D6・review/code.md R40）
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        let lock = crate::launch::try_acquire_lock(dir.path())
            .unwrap()
            .unwrap();
        write_alive(dir.path(), "0.4.0", Some(&lock)).unwrap();
        drop(lock);
        assert!(!request_handoff_if_running(&layout, "0.5.0").unwrap());
        assert!(layout.alive_path().exists());
        assert!(!layout.handoff_path().exists());
        let held = crate::launch::try_acquire_lock(dir.path())
            .unwrap()
            .unwrap();
        assert!(request_handoff_if_running(&layout, "0.5.0").unwrap());
        assert!(!layout.alive_path().exists());
        assert!(layout.handoff_path().exists());
        drop(held);
    }

    #[test]
    fn ch37_update_treats_a_fresh_lockless_alive_marker_as_running() {
        // ロックを持たない前の版が動いていれば、ロックが取れても止まるよう頼む（review/code.md R14）
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        let write = |age: i64| {
            std::fs::write(
                layout.alive_path(),
                serde_json::to_vec(&Alive {
                    version: "0.4.0".into(),
                    at: Utc::now() - chrono::Duration::seconds(age),
                    lock: false,
                })
                .unwrap(),
            )
            .unwrap();
        };
        write(30);
        assert!(collector_is_running(&layout), "30 秒前の前の版の印");
        write(119);
        assert!(collector_is_running(&layout), "119 秒前の前の版の印");
        write(121);
        assert!(!collector_is_running(&layout), "121 秒前の前の版の印");
    }

    #[test]
    fn st58_update_uses_channel_specific_executable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(OFFICIAL_EXECUTABLE_NAME), b"official").unwrap();
        std::fs::write(dir.path().join(DEV_EXECUTABLE_NAME), b"dev").unwrap();
        assert_eq!(
            update_executable(dir.path(), Channel::Official).unwrap(),
            dir.path().join(OFFICIAL_EXECUTABLE_NAME)
        );
        assert_eq!(
            update_executable(dir.path(), Channel::Dev).unwrap(),
            dir.path().join(DEV_EXECUTABLE_NAME)
        );
    }

    #[test]
    fn ch37_update_does_not_count_an_alive_marker_written_before_the_spawn() {
        // 前に試した同じ版の生存印が残っていても、起こした後に書かれた印でなければ動き出したと読まない（review/code.md R21）
        let dir = tempfile::tempdir().unwrap();
        let layout = UpdateLayout::new(dir.path());
        let spawned_at = Utc::now();
        let before = spawned_at - chrono::Duration::seconds(20);
        std::fs::write(
            layout.alive_path(),
            serde_json::json!({ "version": "0.5.0", "at": before, "lock": true }).to_string(),
        )
        .unwrap();
        assert!(!wait_for_alive(&layout, "0.5.0", Duration::from_millis(250), spawned_at).unwrap());
        // 起こした後に書かれた印は数える
        std::fs::write(
            layout.alive_path(),
            serde_json::json!({ "version": "0.5.0", "at": Utc::now(), "lock": true }).to_string(),
        )
        .unwrap();
        assert!(wait_for_alive(&layout, "0.5.0", Duration::from_secs(2), spawned_at).unwrap());
    }
}
