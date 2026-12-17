// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH37 の実行時試験の道具（`runtime_windows.rs` が `#[path]` で取り込む）。
//!
//! 試験の組み立ての実行ファイルを、使い捨ての置き場の中へ写して**本物のプロセス**として起こす。
//! 置き場・自動起動の台本の場所（`APPDATA`）・通知の記録・タスクの名前はすべて使い捨てで、
//! 本物の置き場・タスク `ashiato-collector`・`ashiato-collector-dev` に触れない。
//! 終わりに、置き場の中の実行ファイルから起きたプロセスを全部終わらせ、使い捨てのタスクを消す。
#![allow(clippy::unwrap_used, dead_code)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ashiato_build_stamp::Channel;
use chrono::{DateTime, Utc};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// 試験の組み立ての収集アプリ（`cargo test` が一緒に作る）。
pub const TEST_EXE: &str = env!("CARGO_BIN_EXE_ashiato-collector-windows");

/// 起こしたプロセス（窓を持つ側も持たない側も）の様子。
#[derive(Debug, Clone)]
pub struct Proc {
    pub pid: u32,
    pub exe: String,
    pub cmd: Vec<String>,
}

impl Proc {
    pub fn has_arg(&self, arg: &str) -> bool {
        self.cmd.iter().any(|a| a == arg)
    }
}

/// `起動して終わる` 側の結果（標準出力は置き場の中のファイルに受ける）。
#[derive(Debug)]
pub struct Out {
    pub code: Option<i32>,
    pub text: String,
}

/// 生存印 `update-alive.json` の中身。
#[derive(Debug, Clone)]
pub struct Alive {
    pub version: String,
    pub at: DateTime<Utc>,
    pub lock: bool,
}

pub fn channel() -> Channel {
    ashiato_build_stamp::channel(env!("ASHIATO_VERSION"))
}

/// 使い捨ての置き場と、そこで起こすプロセスの面倒を見る。落ちても消す。
pub struct Sandbox {
    tmp: tempfile::TempDir,
    root: PathBuf,
    pub exe: PathBuf,
    pub task: String,
    extra_env: Vec<(String, String)>,
    label_pubkey: String,
    out_count: std::cell::Cell<u32>,
}

impl Sandbox {
    pub fn new() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("ch37-")
            .tempdir()
            .expect("使い捨ての置き場を作れない");
        // runner の短い名前（RUNNER~1）と OS が返す実行ファイルの道を揃える
        let root = normalize(&std::fs::canonicalize(tmp.path()).unwrap());
        for dir in ["appdata", "bin"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::create_dir_all(root.join("appdata/ashiato/collector")).unwrap();
        let name = match channel() {
            Channel::Official => "ashiato-collector-windows.exe",
            Channel::Dev => "ashiato-collector-dev.exe",
        };
        let exe = root.join("bin").join(name);
        std::fs::copy(TEST_EXE, &exe).expect("試験の実行ファイルを写せない");
        let (private, public, label_pubkey) = test_label_key(&root);
        sign_executable(&exe, &private, &public);
        let unique = uuid::Uuid::new_v4().simple().to_string();
        Self {
            tmp,
            root,
            exe,
            task: format!("ashiato-ch37-test-{}", &unique[..12]),
            extra_env: Vec::new(),
            label_pubkey,
            out_count: std::cell::Cell::new(0),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `ASHIATO_STATE_DIR` に渡す根（開発版の置き場はこの中の `dev`）。
    pub fn state_root(&self) -> PathBuf {
        self.appdata().join("ashiato/collector")
    }

    /// 収集アプリが実際に使う置き場。
    pub fn state_dir(&self) -> PathBuf {
        match channel() {
            Channel::Official => self.state_root(),
            Channel::Dev => self.state_root().join("dev"),
        }
    }

    pub fn appdata(&self) -> PathBuf {
        self.root.join("appdata")
    }

    pub fn toast_log(&self) -> PathBuf {
        self.root.join("toast.log")
    }

    /// 以後に起こすプロセスへ環境変数を足す。
    pub fn set_env(&mut self, key: &str, value: impl Into<String>) {
        self.extra_env.retain(|(k, _)| k != key);
        self.extra_env.push((key.to_owned(), value.into()));
    }

    /// 使い捨ての置き場で設定済みの収集アプリを起こす命令（試験の差し込み入り）。
    pub fn command_for(&self, exe: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(exe);
        c.args(args)
            .env("ASHIATO_CONFIG_FROM_ENV", "1")
            .env("ASHIATO_BASE_URL", "http://127.0.0.1:9")
            .env("ASHIATO_API_TOKEN", "token-for-ch37-0123456789")
            .env("ASHIATO_USER_ID", "11111111-1111-1111-1111-111111111111")
            .env("ASHIATO_DEVICE_ID", "pc-ch37")
            .env("ASHIATO_STATE_DIR", self.state_root())
            .env("APPDATA", self.appdata())
            .env("LOCALAPPDATA", self.appdata())
            .env("ASHIATO_COLLECTOR_TEST_TOAST_LOG", self.toast_log())
            .env("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY", &self.label_pubkey)
            .env("ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS", "2500")
            .env("ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS", "2500");
        for (k, v) in &self.extra_env {
            c.env(k, v);
        }
        c
    }

    pub fn command(&self, args: &[&str]) -> Command {
        self.command_for(&self.exe, args)
    }

    /// 設定の無い置き場で起こす命令（送り先も資格情報も渡さない）。
    pub fn bare_command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env("ASHIATO_STATE_DIR", self.state_root())
            .env("APPDATA", self.appdata())
            .env("LOCALAPPDATA", self.appdata())
            .env("ASHIATO_COLLECTOR_TEST_TOAST_LOG", self.toast_log())
            .env("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY", &self.label_pubkey)
            .env("ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS", "2500")
            .env("ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS", "2500");
        c
    }

    /// タスク スケジューラが起こすプロセスへ渡す環境変数（`UserEnv` に書く）。
    pub fn config_env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("ASHIATO_CONFIG_FROM_ENV", "1".to_owned()),
            ("ASHIATO_BASE_URL", "http://127.0.0.1:9".to_owned()),
            ("ASHIATO_API_TOKEN", "token-for-ch37-0123456789".to_owned()),
            (
                "ASHIATO_USER_ID",
                "11111111-1111-1111-1111-111111111111".to_owned(),
            ),
            ("ASHIATO_DEVICE_ID", "pc-ch37".to_owned()),
            ("ASHIATO_STATE_DIR", self.state_root().display().to_string()),
            (
                "ASHIATO_COLLECTOR_TEST_TOAST_LOG",
                self.toast_log().display().to_string(),
            ),
            (
                "ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY",
                self.label_pubkey.clone(),
            ),
        ]
    }

    /// 起こして、終わるまで待つ（`timeout` を過ぎたら落とす）。標準出力は置き場の中のファイルへ受ける
    /// （収集のプロセスが窓の道具を握ったままでも読み終わる）。
    pub fn run_with(&self, mut cmd: Command, stdin: Option<&str>, timeout: Duration) -> Out {
        let n = self.out_count.get() + 1;
        self.out_count.set(n);
        let path = self.root.join(format!("run-{n}.out"));
        let file = std::fs::File::create(&path).unwrap();
        cmd.stdout(Stdio::from(file.try_clone().unwrap()))
            .stderr(Stdio::from(file))
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        let mut child = cmd.spawn().expect("起こせない");
        if let Some(text) = stdin {
            let mut pipe = child.stdin.take().unwrap();
            let _ = pipe.write_all(text.as_bytes());
        }
        let start = Instant::now();
        let code = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status.code();
            }
            if start.elapsed() > timeout {
                let _ = child.kill();
                panic!("{timeout:?} のうちに終わらない: {:?}", cmd);
            }
            // timing-ok: 起こしたプロセスの終わりを見る間隔で、ほかの完了の条件はない。
            std::thread::sleep(Duration::from_millis(50));
        };
        Out {
            code,
            text: std::fs::read_to_string(&path).unwrap_or_default(),
        }
    }

    pub fn run(&self, args: &[&str]) -> Out {
        self.run_with(self.command(args), None, Duration::from_secs(120))
    }

    // ---- 置き場の中を読む ------------------------------------------------

    pub fn alive(&self) -> Option<Alive> {
        let text = std::fs::read_to_string(self.state_dir().join("update-alive.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        Some(Alive {
            version: v["version"].as_str()?.to_owned(),
            at: v["at"].as_str()?.parse().ok()?,
            lock: v["lock"].as_bool().unwrap_or(false),
        })
    }

    /// `\"` を戻した未送信の中身（記録は `raw` の中に文字列で入っている）。
    pub fn outbox(&self) -> String {
        std::fs::read_to_string(self.state_dir().join("outbox.jsonl"))
            .unwrap_or_default()
            .replace("\\\"", "\"")
    }

    /// 未送信の記録の中身（`payload`）のうち、種別が `kind` のもの。
    pub fn records(&self, kind: &str) -> Vec<serde_json::Value> {
        std::fs::read_to_string(self.state_dir().join("outbox.jsonl"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .map(|row| row["payload"].clone())
            .filter(|p| p["kind"] == kind)
            .collect()
    }

    /// 未送信の記録の種別と題（落ちたときの手がかり。中身は出さない）。
    pub fn kinds(&self) -> Vec<String> {
        std::fs::read_to_string(self.state_dir().join("outbox.jsonl"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .map(|row| {
                let p = &row["payload"];
                format!(
                    "{}:{}",
                    p["kind"].as_str().unwrap_or("?"),
                    p["title"].as_str().unwrap_or("")
                )
            })
            .collect()
    }

    pub fn outbox_lines(&self) -> usize {
        self.outbox().lines().count()
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(self.state_dir().join("collector.log")).unwrap_or_default()
    }

    pub fn log_count(&self, needle: &str) -> usize {
        self.log().matches(needle).count()
    }

    /// 出した通知（試験の組み立ては通知の代わりに 1 行ずつ書く）。
    pub fn toasts(&self) -> Vec<String> {
        std::fs::read_to_string(self.toast_log())
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    pub fn last_seen_text(&self) -> Option<String> {
        std::fs::read_to_string(self.state_dir().join("last-seen.txt")).ok()
    }

    /// 置き場の中のファイルの名前の一覧（再帰。道は置き場からの相対）。
    pub fn tree(&self, dir: &Path) -> Vec<String> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                out.push(path.strip_prefix(base).unwrap().display().to_string());
                if path.is_dir() {
                    walk(base, &path, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    /// 置き場の `settings.json` に送り先だけ書く（更新の窓が配布元の差し込みを読む条件）。
    pub fn write_settings(&self) {
        let dir = self.state_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.json"),
            br#"{"base_url":"http://127.0.0.1:9"}"#,
        )
        .unwrap();
    }

    // ---- ロックと生死 ------------------------------------------------------

    /// 誰かが `collector.lock` を持っているか。
    pub fn lock_held(&self) -> bool {
        matches!(
            ashiato_collector_windows::launch::try_acquire_lock(&self.state_dir()),
            Ok(None)
        )
    }

    pub fn procs(&self) -> Vec<Proc> {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::Always)
                .with_cmd(UpdateKind::Always),
        );
        let root = self.root.display().to_string().to_lowercase();
        sys.processes()
            .values()
            .filter_map(|p| {
                let exe = normalize(p.exe()?).display().to_string();
                exe.to_lowercase().starts_with(&root).then(|| Proc {
                    pid: p.pid().as_u32(),
                    exe,
                    cmd: p
                        .cmd()
                        .iter()
                        .map(|a| a.to_string_lossy().into_owned())
                        .collect(),
                })
            })
            .collect()
    }

    /// 窓を持たない収集のプロセス（引数 `--collect`）。
    pub fn collectors(&self) -> Vec<Proc> {
        self.procs()
            .into_iter()
            .filter(|p| p.has_arg("--collect"))
            .collect()
    }

    /// 起こす側（`--collect` を持たない）のプロセス。
    pub fn starters(&self) -> Vec<Proc> {
        self.procs()
            .into_iter()
            .filter(|p| !p.has_arg("--collect"))
            .collect()
    }

    /// 本当に終わらせる（`taskkill /F`）。終わってロックが外れるまで待つ。
    pub fn kill(&self, pid: u32) {
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    pub fn kill_collectors(&self) {
        for p in self.collectors() {
            self.kill(p.pid);
        }
        self.wait(
            "収集のプロセスが終わる",
            Duration::from_secs(20),
            || self.collectors().is_empty() && !self.lock_held(),
        );
    }

    /// 条件が成り立つまで待つ。過ぎたら `what` を言って落とす。
    pub fn wait(&self, what: &str, timeout: Duration, mut cond: impl FnMut() -> bool) {
        let start = Instant::now();
        while !cond() {
            assert!(
                start.elapsed() < timeout,
                "{timeout:?} のうちに「{what}」にならない\nlog:\n{}\n未送信の記録の種別: {:?}",
                self.log(),
                self.kinds()
            );
            // timing-ok: 外のプロセスの状態を見る間隔で、ほかの完了の条件はない。
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// 生存印が `since` より後の時刻で、ロックを持つ版が書いたものになるまで待つ。
    pub fn wait_alive_after(&self, since: DateTime<Utc>, timeout: Duration) -> Alive {
        self.wait(
            "生存印が新しい時刻で書かれる",
            timeout,
            || self.alive().is_some_and(|a| a.at > since && a.lock),
        );
        self.alive().unwrap()
    }

    /// 手で起動して、収集が始まるまで待つ（窓に結果が出て、生存印が書かれている）。
    pub fn start_collecting(&self) -> Out {
        let before = Utc::now();
        let out = self.run(&[]);
        assert_eq!(out.code, Some(0), "起動の窓: {}", out.text);
        self.wait_alive_after(before, Duration::from_secs(30));
        out
    }

    /// 収集のプロセスが 1 つ動いていることを確かめる。
    pub fn assert_one_collector(&self) {
        let procs = self.collectors();
        assert_eq!(procs.len(), 1, "収集のプロセス: {procs:?}");
    }

    // ---- タスク スケジューラ ---------------------------------------------------

    pub fn task_xml(&self) -> Option<String> {
        let out = Command::new(ashiato_collector_windows::schedule::schtasks_program())
            .args(["/Query", "/XML", "/TN", &self.task])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn run_task(&self) {
        let out = Command::new(ashiato_collector_windows::schedule::schtasks_program())
            .args(["/Run", "/TN", &self.task])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "schtasks /Run: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    /// タスクの今の状態（`Ready` / `Running` / `Disabled` など。表示の言語に依らない列挙の名前）。
    pub fn task_state(&self) -> Option<String> {
        let out = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("(Get-ScheduledTask -TaskName '{}').State", self.task),
            ])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    pub fn delete_task(&self) {
        let _ = Command::new(ashiato_collector_windows::schedule::schtasks_program())
            .args(["/Delete", "/F", "/TN", &self.task])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn base64(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    let output = Command::new("openssl")
        .args(["base64", "-A", "-in"])
        .arg(file.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

pub fn test_label_key(root: &Path) -> (PathBuf, PathBuf, String) {
    let private = root.join("st64-label-test-key.pem");
    let public = root.join("st64-label-test-key.pub");
    assert!(Command::new("openssl")
        .args(["genpkey", "-algorithm", "Ed25519", "-out"])
        .arg(&private)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("openssl")
        .args(["pkey", "-in"])
        .arg(&private)
        .args(["-pubout", "-out"])
        .arg(&public)
        .status()
        .unwrap()
        .success());
    let public_bytes = ashiato_build_stamp::read_ed25519_public_key(&public).unwrap();
    (private, public, base64(&public_bytes))
}

pub fn sign_executable(exe: &Path, private: &Path, public: &Path) {
    use sha2::{Digest as _, Sha256};

    let digest = format!("{:x}", Sha256::digest(std::fs::read(exe).unwrap()));
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(ashiato_build_stamp::read_ed25519_public_key(public).unwrap())
    )[..16]
        .to_owned();
    let message = format!(
        "ashiato-label 1\nnumber {}\ncommit {}\nsha256 {digest} ashiato-setup.exe\nsha256 {digest} ashiato-server.exe\nsha256 {digest} ashiato-updater.exe\nsha256 {digest} ashiato-collector-windows.exe\nkey {fingerprint}\n",
        env!("ASHIATO_VERSION"),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    );
    let message_path = exe.with_file_name("st64-label-message");
    let raw_signature = exe.with_file_name("st64-label-signature");
    std::fs::write(&message_path, message.as_bytes()).unwrap();
    assert!(Command::new("openssl")
        .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
        .arg(private)
        .args(["-in"])
        .arg(&message_path)
        .args(["-out"])
        .arg(&raw_signature)
        .status()
        .unwrap()
        .success());
    std::fs::write(
        exe.with_file_name(format!(
            "ashiato-label-{}-build.sig",
            env!("ASHIATO_VERSION")
        )),
        format!(
            "{message}signature {}\n",
            base64(&std::fs::read(raw_signature).unwrap())
        ),
    )
    .unwrap();
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.delete_task();
        for p in self.procs() {
            self.kill(p.pid);
        }
        let start = Instant::now();
        while !self.procs().is_empty() && start.elapsed() < Duration::from_secs(15) {
            // timing-ok: 後片付けで終わりを見る間隔。
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = &self.tmp;
    }
}

/// `\\?\` を外した道。
pub fn normalize(path: &Path) -> PathBuf {
    let text = path.display().to_string();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned())
}

// ---- 更新の配布物を返す手元の受け手 -----------------------------------------

/// 版 `version` の配布物（zip）と署名ファイルを返す手元の受け手（ST58 の試験と同じ形。版の一覧・配布物・署名ファイル）。
/// 署名ファイルは公開リリースの別の配布物（`ashiato-label-<版>-build.sig`）として載せる —— 正式版の更新は
/// それが無いと入れ替えない（ST64 review/code.md R14・R29）。
pub struct ReleaseServer {
    pub url: String,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl ReleaseServer {
    pub fn start(version: &str, archive: Vec<u8>, signature: Vec<u8>) -> Self {
        use sha2::Digest as _;
        let digest = format!("sha256:{:x}", sha2::Sha256::digest(&archive));
        let releases = format!(
            r#"[{{"tag_name":"v{version}","draft":false,"assets":[{{"name":"ashiato-collector-windows-{version}-x86_64.zip","browser_download_url":"https://github.com/rai-256/ashiato/releases/download/v{version}/asset.zip","digest":"{digest}"}},{{"name":"ashiato-label-{version}-build.sig","browser_download_url":"https://github.com/rai-256/ashiato/releases/download/v{version}/label.sig"}}]}}]"#
        )
        .into_bytes();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(180);
            while !flag.load(Ordering::Relaxed) && Instant::now() < deadline {
                let Ok((mut stream, _)) = listener.accept() else {
                    // timing-ok: 受け口の待ち。止める合図は上の旗。
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };
                let _ = stream.set_nonblocking(false);
                let mut request = [0_u8; 4096];
                let n = stream.read(&mut request).unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..n]);
                let first = head.lines().next().unwrap_or_default();
                let body = if first.contains(".zip") {
                    &archive
                } else if first.contains(".sig") {
                    &signature
                } else {
                    &releases
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        Self {
            url,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for ReleaseServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// 配布物の zip。**圧縮する** —— 受け取る側は本体を 10 MB までしか読まず、
/// 試験の組み立ての実行ファイルは圧縮しないと超える。
pub fn zip_of(entry: &str, bytes: &[u8]) -> Vec<u8> {
    zip_files(&[(entry, bytes)])
}

pub fn zip_files(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    for (entry, bytes) in entries {
        zip.start_file(
            *entry,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    out
}

// ---- 利用者の環境変数（タスクが起こしたプロセスへ渡す） -----------------------

/// タスクが有効か。無い・読めなければ `None`。
pub fn task_enabled(name: &str) -> Option<bool> {
    let out = Command::new(ashiato_collector_windows::schedule::schtasks_program())
        .args(["/Query", "/XML", "/TN", name])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(!String::from_utf8_lossy(&out.stdout).contains("<Enabled>false</Enabled>"))
}

fn set_task_enabled(name: &str, enabled: bool) -> bool {
    Command::new(ashiato_collector_windows::schedule::schtasks_program())
        .args([
            "/Change",
            "/TN",
            name,
            if enabled { "/ENABLE" } else { "/DISABLE" },
        ])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// 試験が無効にした本物のタスクの名前を残す場所。プロセスごと落ちて `Drop` が走らなかったとき、
/// 次の試験が「元から無効」と見て有効へ戻さず、利用者の自動起動が止まったままになるのを防ぐ。
const DISABLED_MARK_KEY: &str = r"Software\ashiato-ch37-test";
const DISABLED_MARK_VALUE: &str = "DisabledTasks";

pub fn read_disabled_mark() -> Vec<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(DISABLED_MARK_KEY)
        .and_then(|k| k.get_value::<String, _>(DISABLED_MARK_VALUE))
        .map(|v| {
            v.split('|')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn write_disabled_mark(names: &[String]) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(DISABLED_MARK_KEY) {
        let _ = k.set_value(DISABLED_MARK_VALUE, &names.join("|"));
    }
}

fn clear_disabled_mark() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(DISABLED_MARK_KEY);
}

/// 名前のタスクを、試験の間だけ無効にする。前の試験が落ちて印を残していれば、その試験が無効にしたタスクを先に有効へ戻す。
/// 戻すのは `Drop`（と、落ちた後の次の試験の `new`）。元から無効だったものには触れない。
pub struct TasksOff {
    disabled: Vec<String>,
}

impl TasksOff {
    pub fn new(names: &[&str]) -> Self {
        for name in read_disabled_mark() {
            set_task_enabled(&name, true);
        }
        clear_disabled_mark();
        let mut disabled: Vec<String> = Vec::new();
        for name in names {
            if task_enabled(name) == Some(true) {
                // 無効にする前に印を書く（間で落ちても、有効のものを有効へ戻すだけで害は無い）
                let mut marked = disabled.clone();
                marked.push((*name).to_owned());
                write_disabled_mark(&marked);
                if set_task_enabled(name, false) {
                    disabled.push((*name).to_owned());
                }
            }
        }
        write_disabled_mark(&disabled);
        Self { disabled }
    }
}

impl Drop for TasksOff {
    fn drop(&mut self) {
        for name in &self.disabled {
            set_task_enabled(name, true);
        }
        clear_disabled_mark();
    }
}

/// タスク スケジューラが起こすプロセスは試験の環境変数を持たない。**利用者の環境変数**（`HKCU\Environment`）に
/// 使い捨ての置き場を書き、落ちても戻す。書いておくのは、タスクが起こしたプロセスが環境を写し取るまでの
/// 数秒だけにする（呼び手が写し取ったのを見てすぐ `drop` する。review/code.md R8）。
///
/// 書いている間に**本物のタスク**が走ると、本物の実行ファイルが試験の置き場・偽の設定で収集を始めてしまう。
/// なので、書く前に本物のタスクを無効にし、戻すときに（元が有効だったものだけ）有効へ戻す。
/// 前の試験が落ちて残した値（置き場が `ch37-` の使い捨て）は、元の値として覚えず消す。
pub struct UserEnv {
    saved: Vec<(String, Option<String>)>,
    /// 値を戻した後で（フィールドの drop で）本物のタスクを有効へ戻す
    _tasks: TasksOff,
}

impl UserEnv {
    pub fn set(vars: &[(&str, String)]) -> Self {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS};
        use winreg::RegKey;
        let tasks = TasksOff::new(&[
            ashiato_collector_windows::schedule::task_name(Channel::Official),
            ashiato_collector_windows::schedule::task_name(Channel::Dev),
        ]);
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("Environment", KEY_ALL_ACCESS)
            .unwrap();
        let stale = key
            .get_value::<String, _>("ASHIATO_STATE_DIR")
            .is_ok_and(|v| v.contains(r"\ch37-"));
        let mut saved = Vec::new();
        for (name, value) in vars {
            let old = key.get_value::<String, _>(name).ok();
            saved.push(((*name).to_owned(), if stale { None } else { old }));
            key.set_value(name, value).unwrap();
        }
        Self {
            saved,
            _tasks: tasks,
        }
    }
}

impl Drop for UserEnv {
    fn drop(&mut self) {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS};
        use winreg::RegKey;
        if let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Environment", KEY_ALL_ACCESS)
        {
            for (name, old) in &self.saved {
                match old {
                    Some(value) => {
                        let _ = key.set_value(name, value);
                    }
                    None => {
                        let _ = key.delete_value(name);
                    }
                }
            }
        }
    }
}

/// 利用者の本物の自動起動の台本を、試験の間だけ守る。タスクが起こす収集アプリは試験の `APPDATA` を持たず、
/// 前の形の台本があれば自分の実行ファイルを指すよう書き直してしまう。終わりに元の中身へ戻す（無ければ消す）。
pub struct StartupScriptGuard {
    path: PathBuf,
    saved: Option<Vec<u8>>,
}

impl StartupScriptGuard {
    pub fn new() -> Self {
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        let path = PathBuf::from(appdata)
            .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
            .join(ashiato_collector_windows::autostart::entry_name(channel()));
        let saved = std::fs::read(&path).ok();
        Self { path, saved }
    }
}

impl Drop for StartupScriptGuard {
    fn drop(&mut self) {
        match &self.saved {
            Some(bytes) => {
                let _ = std::fs::write(&self.path, bytes);
            }
            None => {
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }
}

// ---- コンソールの窓 -------------------------------------------------------

/// いま見えているコンソールの窓（クラスが `ConsoleWindowClass` か `CASCADIA_HOSTING_WINDOW_CLASS`）の HWND。
pub fn console_windows() -> std::collections::HashSet<isize> {
    use uiautomation::UIAutomation;
    let mut found = std::collections::HashSet::new();
    let Ok(a) = UIAutomation::new() else {
        return found;
    };
    let (Ok(walker), Ok(root)) = (a.get_control_view_walker(), a.get_root_element()) else {
        return found;
    };
    let mut cur = walker.get_first_child(&root).ok();
    while let Some(w) = cur {
        if w.get_classname()
            .is_ok_and(|c| c == "ConsoleWindowClass" || c == "CASCADIA_HOSTING_WINDOW_CLASS")
        {
            if let Ok(handle) = w.get_native_window_handle() {
                found.insert(handle.into());
            }
        }
        cur = walker.get_next_sibling(&w).ok();
    }
    found
}

/// 窓の名前が `title` のコンソールの窓を閉じる合図（`WM_CLOSE`）で閉じる。
pub fn close_window_titled(title: &str, timeout: Duration) {
    use uiautomation::patterns::UIWindowPattern;
    use uiautomation::UIAutomation;
    let a = UIAutomation::new().unwrap();
    let start = Instant::now();
    loop {
        let walker = a.get_control_view_walker().unwrap();
        let root = a.get_root_element().unwrap();
        let mut cur = walker.get_first_child(&root).ok();
        while let Some(w) = cur {
            if w.get_name().is_ok_and(|n| n == title) {
                let pattern: UIWindowPattern = w.get_pattern().expect("窓の操作を取れない");
                pattern.close().expect("窓を閉じられない");
                return;
            }
            cur = walker.get_next_sibling(&w).ok();
        }
        assert!(
            start.elapsed() < timeout,
            "名前 {title:?} の窓が {timeout:?} のうちに現れない"
        );
        // timing-ok: UI Automation に窓が現れるまでの再試行間隔で、別の完了条件はない。
        std::thread::sleep(Duration::from_millis(200));
    }
}
