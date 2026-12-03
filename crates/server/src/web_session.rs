// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 画面のログイン（ST28 / design D1 / D2 / D3 / D16 / D17 / D18）。
//! 合言葉・印・その SHA-256 はログにも応答にも出さない（製造準備 A-2）。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use argon2::{Algorithm, Argon2, PasswordHash, PasswordVerifier};
use axum::{
    body::Bytes,
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse as _, Response},
    Json,
};
use base64::Engine as _;
use hmac::{Hmac, Mac as _};
use rand::RngCore as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::access_log::{via_of, AccessEntry};
use crate::{internal_at, token_matches, App};
use ashiato_build_stamp::Channel;

/// 印を運ぶ cookie の名前（D3）。
pub const COOKIE_NAME: &str = "ashiato_session";

/// 系統ごとの画面ログイン用 cookie 名を返す。
pub const fn cookie_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Dev => "ashiato_session_dev",
        Channel::Official => COOKIE_NAME,
    }
}
/// cookie の寿命。ブラウザは 400 日に切り詰める（D18）ので、それを最大として使うたびに出し直す。
const COOKIE_MAX_AGE_SECS: u64 = 400 * 24 * 60 * 60;
/// 画面の合言葉の下限（D16（仮））。
const MIN_WEB_PASSWORD_LEN: usize = 16;
const MIN_WEB_SESSION_KEY_LEN: usize = 16;
/// 雛形の合言葉の頭（`.env.example`。D16（仮））。
const PLACEHOLDER_PREFIX: &str = "change-me";
/// 失敗を数える窓と上限（D17（仮））。
const THROTTLE_WINDOW: Duration = Duration::from_secs(60);
const THROTTLE_MAX_FAILURES: usize = 10;

/// 呼び出し元の種類（D1）。認められなかった求めは `Err(401)` で返るので、ここに `none` は無い。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    WebSession,
    ApiToken,
    /// 衛星の資格情報（ST29 / D8）。番号（uuid）だけを持つ。識別子の文字列は持たない（D4）。
    Satellite {
        satellite: Uuid,
        credential: Uuid,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct SharedSecrets {
    api_token: String,
    web_password: WebPassword,
    tag: Vec<u8>,
}

#[derive(Clone, Debug)]
enum WebPassword {
    Plain(String),
    Verifier(String),
}

impl SharedSecrets {
    pub(crate) fn from_password(api_token: String, session_key: &str, web_password: &str) -> Self {
        Self {
            api_token,
            web_password: WebPassword::Plain(web_password.to_owned()),
            tag: secret_tag(session_key, web_password),
        }
    }

    pub(crate) fn from_verifier(api_token: String, session_key: &str, verifier: &str) -> Self {
        Self {
            api_token,
            web_password: WebPassword::Verifier(verifier.to_owned()),
            tag: secret_tag_for_verifier(session_key, verifier),
        }
    }

    pub(crate) fn api_token(&self) -> &str {
        &self.api_token
    }
    pub(crate) fn tag(&self) -> &[u8] {
        &self.tag
    }
    pub(crate) fn with_api_token(&self, api_token: String) -> Self {
        let mut next = self.clone();
        next.api_token = api_token;
        next
    }
    fn accepts(&self, password: &str) -> bool {
        match &self.web_password {
            WebPassword::Plain(expected) => {
                !password.is_empty() && token_matches(password, expected)
            }
            WebPassword::Verifier(verifier) => verify_password_verifier(verifier, password),
        }
    }
}

impl Caller {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WebSession => "web_session",
            Self::ApiToken => "api_token",
            Self::Satellite { .. } => "satellite",
        }
    }
}

/// 起動を拒む画面の合言葉の理由の種別（D16）。値は出さない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebPasswordRefusal {
    Missing,
    TooShort,
    /// `.env.example` の雛形（`change-me` で始まる）のまま（D16（仮））。
    Placeholder,
    SameAsApiToken,
    Malformed,
    RawPasswordPresent,
    /// 開発の口（環境変数で起こす形）に照らすための値が渡された。開発の口は元の値の形だけ（D8）。
    VerifierInDevelopment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebSessionKeyRefusal {
    Missing,
    TooShort,
    SameAsApiToken,
    SameAsWebPassword,
}

impl WebSessionKeyRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::TooShort => "too_short",
            Self::SameAsApiToken => "same_as_api_token",
            Self::SameAsWebPassword => "same_as_web_password",
        }
    }
}

impl WebPasswordRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::TooShort => "too_short",
            Self::Placeholder => "placeholder",
            Self::SameAsApiToken => "same_as_api_token",
            Self::Malformed => "malformed",
            Self::RawPasswordPresent => "raw_password_present",
            Self::VerifierInDevelopment => "verifier_in_development",
        }
    }
}

/// 起動時の画面の合言葉の検査。無い・16 文字未満・雛形のまま（`change-me` で始まる）・
/// API の合言葉と同じなら拒む。雛形の判定は `tools/db-roles.sh` と同じ（D16（仮））。
pub fn check_web_password(
    web_password: Option<&str>,
    api_token: &str,
) -> Result<(), WebPasswordRefusal> {
    match web_password {
        None | Some("") => Err(WebPasswordRefusal::Missing),
        Some(p) if p.chars().count() < MIN_WEB_PASSWORD_LEN => Err(WebPasswordRefusal::TooShort),
        Some(p) if p.starts_with(PLACEHOLDER_PREFIX) => Err(WebPasswordRefusal::Placeholder),
        Some(p) if token_matches(p, api_token) => Err(WebPasswordRefusal::SameAsApiToken),
        Some(_) => Ok(()),
    }
}

/// 画面から差し替える新しい合言葉を、インストーラと同じ順序で検査する。
pub(crate) fn validate_new_web_password(
    new_password: &str,
    confirmation: &str,
    api_token: &str,
    session_key: &str,
) -> Result<(), &'static str> {
    if new_password.chars().count() < MIN_WEB_PASSWORD_LEN {
        return Err("too_short");
    }
    if new_password.starts_with(PLACEHOLDER_PREFIX) {
        return Err("placeholder");
    }
    if token_matches(new_password, api_token) {
        return Err("same_as_api_token");
    }
    if token_matches(new_password, session_key) {
        return Err("same_as_session_key");
    }
    if new_password != confirmation {
        return Err("mismatch");
    }
    Ok(())
}

/// 照らす形の設定にある PHC 文字列を検査し、API の合言葉との一致も拒む。
pub fn check_web_password_verifier(
    verifier: Option<&str>,
    api_token: &str,
) -> Result<(), WebPasswordRefusal> {
    let verifier = verifier
        .filter(|value| !value.is_empty())
        .ok_or(WebPasswordRefusal::Missing)?;
    let hash = PasswordHash::new(verifier).map_err(|_| WebPasswordRefusal::Malformed)?;
    if hash.algorithm != Algorithm::Argon2id.ident() {
        return Err(WebPasswordRefusal::Malformed);
    }
    check_verifier_against_api(verifier, api_token)
}

/// インストールした形では、元の画面の合言葉を設定に置かない。
pub fn check_installed_password_configuration(
    raw_password: Option<&str>,
    verifier: Option<&str>,
) -> Result<(), WebPasswordRefusal> {
    if raw_password.is_some() {
        return Err(WebPasswordRefusal::RawPasswordPresent);
    }
    if verifier.is_none() {
        return Err(WebPasswordRefusal::Missing);
    }
    Ok(())
}

/// PHC 文字列と入力値を Argon2id で照合する。
pub fn verify_password_verifier(verifier: &str, password: &str) -> bool {
    PasswordHash::new(verifier).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

pub(crate) fn password_verifier(password: &str) -> Result<String, argon2::password_hash::Error> {
    use argon2::password_hash::{rand_core::OsRng, SaltString};
    use argon2::PasswordHasher as _;
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

pub fn check_verifier_against_api(
    verifier: &str,
    api_token: &str,
) -> Result<(), WebPasswordRefusal> {
    if verify_password_verifier(verifier, api_token) {
        Err(WebPasswordRefusal::SameAsApiToken)
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn password_verifier_for_test(
    password: &str,
) -> Result<String, argon2::password_hash::Error> {
    use argon2::password_hash::{rand_core::OsRng, SaltString};
    use argon2::PasswordHasher as _;
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

pub fn check_web_session_key(
    key: Option<&str>,
    api_token: &str,
    web_password: &str,
) -> Result<(), WebSessionKeyRefusal> {
    match key {
        None | Some("") => Err(WebSessionKeyRefusal::Missing),
        Some(key) if key.chars().count() < MIN_WEB_SESSION_KEY_LEN => {
            Err(WebSessionKeyRefusal::TooShort)
        }
        Some(key) if token_matches(key, api_token) => Err(WebSessionKeyRefusal::SameAsApiToken),
        Some(key) if token_matches(key, web_password) => {
            Err(WebSessionKeyRefusal::SameAsWebPassword)
        }
        Some(_) => Ok(()),
    }
}

/// 照らす形で `WEB_SESSION_KEY` が画面の合言葉と同じでないかを検査する。
pub fn check_web_session_key_verifier(
    key: Option<&str>,
    api_token: &str,
    verifier: &str,
) -> Result<(), WebSessionKeyRefusal> {
    match key {
        None | Some("") => Err(WebSessionKeyRefusal::Missing),
        Some(key) if key.chars().count() < MIN_WEB_SESSION_KEY_LEN => {
            Err(WebSessionKeyRefusal::TooShort)
        }
        Some(key) if token_matches(key, api_token) => Err(WebSessionKeyRefusal::SameAsApiToken),
        Some(key) if verify_password_verifier(verifier, key) => {
            Err(WebSessionKeyRefusal::SameAsWebPassword)
        }
        Some(_) => Ok(()),
    }
}

/// 合言葉の世代の印（D7）。HMAC-SHA256、鍵は `WEB_SESSION_KEY`。
pub fn secret_tag(session_key: &str, web_password: &str) -> Vec<u8> {
    // HMAC はどの長さの鍵も受ける
    let mut mac = Hmac::<Sha256>::new_from_slice(session_key.as_bytes())
        .unwrap_or_else(|_| unreachable!("HMAC は任意の長さの鍵を受ける"));
    mac.update(b"ashiato-web-session-v1");
    mac.update(web_password.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// 照らす形で使う印の材料。verifier の塩を含め、決め直しで全印を失効させる。
pub fn secret_tag_for_verifier(session_key: &str, verifier: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(session_key.as_bytes())
        .unwrap_or_else(|_| unreachable!("HMAC は任意の長さの鍵を受ける"));
    mac.update(b"ashiato-web-session-v2");
    mac.update(verifier.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

pub(crate) fn sha256(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}

/// ログインの失敗を数える。数は機械全体で 1 つ（D17。呼び出し元ごとに分けない）。
#[derive(Debug, Default)]
pub struct LoginLimiter(Mutex<VecDeque<Instant>>);

impl LoginLimiter {
    fn recent(q: &mut VecDeque<Instant>, now: Instant) -> usize {
        while q
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= THROTTLE_WINDOW)
        {
            q.pop_front();
        }
        q.len()
    }

    /// 窓の中の失敗が上限に達しているか。
    fn throttled(&self) -> bool {
        self.throttled_at(Instant::now())
    }

    fn throttled_at(&self, now: Instant) -> bool {
        let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        Self::recent(&mut q, now) >= THROTTLE_MAX_FAILURES
    }

    fn record_failure(&self) {
        self.record_failure_at(Instant::now());
    }

    fn record_failure_at(&self, now: Instant) {
        let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        Self::recent(&mut q, now);
        q.push_back(now);
    }
}

/// `WEB_SESSION_MAX_AGE_DAYS` の値からログインの期限（日）を決める。**設定が無ければ 0 = 期限なし**（Q6 / D18）。
pub fn session_max_age_days(var: Option<&str>) -> anyhow::Result<u32> {
    match var {
        None => Ok(0),
        Some(v) => v
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("WEB_SESSION_MAX_AGE_DAYS が日数（整数）でない")),
    }
}

/// ログインの合言葉の照合を 1 つずつ通す（ST55 review R23 の security の指摘）。
static LOGIN_CHECK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// 試験が照合の 1 つずつの印を握り、照合を「印を待つ所」で止める（review/code.md R10。
/// 取り消しを照合の途中に、時刻に依らず置くため）。
#[cfg(test)]
pub(crate) async fn hold_login_check_for_test() -> LoginCheckPermit {
    login_check_permit().await
}

/// `LOGIN_CHECK` の印。中身は private で、作れるのは `login_check_permit` だけ
/// （`check_with_permit` が別の semaphore の印を受け取れないように。review/code.md R18）。
pub(crate) struct LoginCheckPermit(#[allow(dead_code)] tokio::sync::SemaphorePermit<'static>);

/// 照合の 1 つずつの印を取る。印は static で、誰も閉じない（review/code.md R9）。
async fn login_check_permit() -> LoginCheckPermit {
    LoginCheckPermit(LOGIN_CHECK.acquire().await.expect("1 つずつの印は閉じない"))
}

/// ログインの設定と状態。`App` が持つ。
#[derive(Clone, Debug)]
pub struct WebLogin {
    pub(crate) secrets: std::sync::Arc<std::sync::RwLock<SharedSecrets>>,
    session_key: String,
    #[cfg(test)]
    password: String,
    #[cfg(test)]
    tag: Vec<u8>,
    /// 0 = 期限なし（D18）。
    max_age_days: u32,
    /// 失敗のたびに待たせる長さ（D17。試験は差し替える）。
    pub(crate) failure_delay: Duration,
    limiter: Arc<LoginLimiter>,
    /// 照合が 1 つずつの印を待ち始めた合図（試験が照合の途中で取り消すため。review/code.md R11・R12）。
    #[cfg(test)]
    check_waiting: Arc<tokio::sync::Notify>,
    /// ログインの照合の後、印の行を書く直前を試験が止める口（ST59 R2）。
    #[cfg(test)]
    cookie_insert_hold: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(test)]
    cookie_insert_waiting: Arc<tokio::sync::Notify>,
    #[cfg(test)]
    cookie_insert_release: Arc<tokio::sync::Notify>,
}

impl WebLogin {
    pub fn new(session_key: &str, web_password: &str, max_age_days: u32) -> Self {
        let secrets = std::sync::Arc::new(std::sync::RwLock::new(SharedSecrets::from_password(
            String::new(),
            session_key,
            web_password,
        )));
        Self::with_secrets(secrets, session_key, max_age_days)
    }

    pub(crate) fn with_secrets(
        secrets: std::sync::Arc<std::sync::RwLock<SharedSecrets>>,
        session_key: &str,
        max_age_days: u32,
    ) -> Self {
        #[cfg(test)]
        let (password, tag) = {
            let shared = secrets.read().expect("secret store poisoned");
            let password = match &shared.web_password {
                WebPassword::Plain(password) => password.clone(),
                WebPassword::Verifier(_) => String::new(),
            };
            (password, shared.tag.clone())
        };
        Self {
            secrets,
            session_key: session_key.to_owned(),
            #[cfg(test)]
            password,
            #[cfg(test)]
            tag,
            max_age_days,
            failure_delay: Duration::from_secs(1),
            limiter: Arc::default(),
            #[cfg(test)]
            check_waiting: Arc::default(),
            #[cfg(test)]
            cookie_insert_hold: Arc::default(),
            #[cfg(test)]
            cookie_insert_waiting: Arc::default(),
            #[cfg(test)]
            cookie_insert_release: Arc::default(),
        }
    }

    pub(crate) fn with_shared_secrets(
        &self,
        secrets: std::sync::Arc<std::sync::RwLock<SharedSecrets>>,
    ) -> Self {
        let mut next = Self::with_secrets(secrets, &self.session_key, self.max_age_days);
        next.failure_delay = self.failure_delay;
        #[cfg(test)]
        {
            next.check_waiting = self.check_waiting.clone();
            next.cookie_insert_hold = self.cookie_insert_hold.clone();
            next.cookie_insert_waiting = self.cookie_insert_waiting.clone();
            next.cookie_insert_release = self.cookie_insert_release.clone();
        }
        next
    }

    /// 照らす形のログイン状態を作る。元の合言葉は保持しない。
    pub fn new_with_verifier(session_key: &str, verifier: &str, max_age_days: u32) -> Self {
        let secrets = std::sync::Arc::new(std::sync::RwLock::new(SharedSecrets::from_verifier(
            String::new(),
            session_key,
            verifier,
        )));
        Self::with_secrets(secrets, session_key, max_age_days)
    }

    /// この login の照合が 1 つずつの印を待ち始めた合図を待つ（並走する他の試験の照合とは混ざらない）。
    /// 合図は溜まらず、作った後の合図だけを受ける（前のログインの照合の合図を拾わない）ので、求めを出す前に作る。
    #[cfg(test)]
    pub(crate) fn check_waiting_for_test(&self) -> tokio::sync::futures::Notified<'_> {
        self.check_waiting.notified()
    }

    /// ログインの照合後・印の行の直前を止める。待ち手を先に作ってから求めを出す。
    #[cfg(test)]
    pub(crate) fn arm_cookie_insert_hold_for_test(&self) -> tokio::sync::futures::Notified<'_> {
        self.cookie_insert_hold
            .store(true, std::sync::atomic::Ordering::Release);
        self.cookie_insert_waiting.notified()
    }

    #[cfg(test)]
    pub(crate) fn release_cookie_insert_hold_for_test(&self) {
        self.cookie_insert_hold
            .store(false, std::sync::atomic::Ordering::Release);
        self.cookie_insert_release.notify_waiters();
    }

    #[cfg(test)]
    async fn wait_before_cookie_insert_for_test(&self) {
        if self
            .cookie_insert_hold
            .load(std::sync::atomic::Ordering::Acquire)
        {
            self.cookie_insert_waiting.notify_waiters();
            self.cookie_insert_release.notified().await;
        }
    }

    #[cfg(test)]
    pub(crate) fn password_for_test(&self) -> &str {
        &self.password
    }

    #[cfg(test)]
    pub(crate) fn session_key_for_test(&self) -> &str {
        &self.session_key
    }

    /// 鍵だけを差し替えた複製。合言葉・期限・失敗の待ちは保つ（鍵を変えて起動し直したときと同じ）。
    #[cfg(test)]
    pub(crate) fn with_session_key_for_test(&self, session_key: &str) -> Self {
        let secrets = self.secrets.read().expect("secret store poisoned");
        let shared = match &secrets.web_password {
            WebPassword::Plain(password) => {
                SharedSecrets::from_password(secrets.api_token.clone(), session_key, password)
            }
            WebPassword::Verifier(verifier) => {
                SharedSecrets::from_verifier(secrets.api_token.clone(), session_key, verifier)
            }
        };
        let mut login = Self::with_secrets(
            std::sync::Arc::new(std::sync::RwLock::new(shared)),
            session_key,
            self.max_age_days,
        );
        login.failure_delay = self.failure_delay;
        login.check_waiting = self.check_waiting.clone();
        login.cookie_insert_hold = self.cookie_insert_hold.clone();
        login.cookie_insert_waiting = self.cookie_insert_waiting.clone();
        login.cookie_insert_release = self.cookie_insert_release.clone();
        login
    }

    #[cfg(test)]
    pub(crate) fn status_for_tag_for_test(&self, tag: &[u8]) -> StatusCode {
        if self.tag == tag {
            StatusCode::NO_CONTENT
        } else {
            StatusCode::UNAUTHORIZED
        }
    }

    #[cfg(test)]
    pub(crate) fn tag_for_test(&self) -> &[u8] {
        &self.tag
    }
}

/// cookie ヘッダから印を取り出す。
pub(crate) fn cookie_token(headers: &HeaderMap, channel: Channel) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find_map(|(k, v)| (k == cookie_name(channel)).then_some(v))
}

fn set_cookie(value: &str, max_age: u64, channel: Channel) -> HeaderValue {
    // 印は base64url なので header に載せられる
    HeaderValue::from_str(&format!(
        "{}={value}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={max_age}",
        cookie_name(channel)
    ))
    .unwrap_or_else(|_| HeaderValue::from_static(""))
}

/// 印が有効か（D3 の有効の条件）。
pub(crate) async fn session_valid(app: &App, headers: &HeaderMap) -> Result<bool, sqlx::Error> {
    let secrets = app.secrets_snapshot();
    session_valid_with_secrets(app, headers, &secrets).await
}

pub(crate) async fn session_valid_with_secrets(
    app: &App,
    headers: &HeaderMap,
    secrets: &SharedSecrets,
) -> Result<bool, sqlx::Error> {
    let Some(token) = cookie_token(headers, app.channel) else {
        return Ok(false);
    };
    let issued: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
        "SELECT issued_at FROM core.web_session
          WHERE token_sha256 = $1 AND revoked_at IS NULL AND secret_tag = $2",
    )
    .bind(sha256(token))
    .bind(secrets.tag())
    .fetch_optional(&app.pool)
    .await?;
    Ok(issued.is_some_and(|at| {
        app.login.max_age_days == 0
            || at + chrono::Duration::days(i64::from(app.login.max_age_days)) > app.now()
    }))
}

/// 最も外側の層。**この求めの認可をここで 1 回だけ判定し**（`crate::AUTHN`。final review R3）、
/// 内側（読み出しの記録・ハンドラ）はその判定を読む。
/// 印で認めた応答には、寿命を出し直す `Set-Cookie` を付ける（D18）。ただし応答がもう
/// `Set-Cookie` を持っているとき（ログイン・ログアウト）は付けない —— 2 本並ぶとブラウザは
/// 後のほう（古い印）を採る（final review R2）。
pub async fn refresh_cookie(State(app): State<App>, req: Request, next: Next) -> Response {
    let secrets = app.secrets_snapshot();
    let token = cookie_token(req.headers(), app.channel).map(str::to_owned);
    let authn = crate::decide_with_secrets(&app, req.headers(), &secrets).await;
    let mut res = crate::AUTHN.scope(authn, next.run(req)).await;
    if let Some(token) = token {
        if authn == crate::Authn::Decided(Some(Caller::WebSession))
            && res.status() != StatusCode::UNAUTHORIZED
            && app.secrets_snapshot().tag() == secrets.tag()
            && !res.headers().contains_key(header::SET_COOKIE)
        {
            res.headers_mut().append(
                header::SET_COOKIE,
                set_cookie(&token, COOKIE_MAX_AGE_SECS, app.channel),
            );
        }
    }
    res
}

/// `POST /session` の本文。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct LoginRequest {
    /// 画面の合言葉
    pub password: String,
}

/// `GET /session` の応答。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SessionState {
    /// `web_session` または `api_token`
    pub credential: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CollectorSetupResponse {
    pub token: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CollectorSetupError {
    pub error: &'static str,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CollectorTokenChangeError {
    pub error: &'static str,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct WebPasswordChangeRequest {
    pub password: String,
    pub new_password: String,
    pub confirmation: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct WebPasswordChangeError {
    pub error: &'static str,
}

fn web_password_entry(
    headers: &HeaderMap,
    caller: Option<Caller>,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        "/web-password".into(),
        "POST".into(),
        outcome,
        status.as_u16(),
    )
}

fn web_password_error(status: StatusCode, error: &'static str) -> Response {
    (status, Json(WebPasswordChangeError { error })).into_response()
}

/// 画面の合言葉を差し替える。認証と設定の書き戻しを一つの `LOGIN_CHECK` の印で直列化する。
#[utoipa::path(post, path = "/web-password", request_body = WebPasswordChangeRequest,
    responses((status = 204), (status = 400, body = WebPasswordChangeError),
              (status = 401), (status = 403, body = WebPasswordChangeError),
              (status = 409, body = WebPasswordChangeError), (status = 415),
              (status = 429), (status = 500, body = WebPasswordChangeError)))]
pub async fn web_password_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    run_to_completion(web_password_post_inner(app, headers, body)).await
}

async fn web_password_post_inner(
    app: App,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let caller = match crate::decided(&app, &headers).await {
        crate::Authn::Decided(caller) => caller,
        crate::Authn::LookupFailed => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    };
    let Some(caller) = caller else {
        app.access
            .write(web_password_entry(
                &headers,
                None,
                "unauthorized",
                StatusCode::UNAUTHORIZED,
            ))
            .await?;
        return Err(unauthorized());
    };
    if caller != Caller::WebSession {
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        return Err((StatusCode::FORBIDDEN, "forbidden".into()));
    }
    if !is_json(&headers) {
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    if std::env::var_os("ASHIATO_SERVICE_MODE").is_none()
        || std::env::var_os("ASHIATO_SETTINGS_PATH").is_none()
    {
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::CONFLICT,
            ))
            .await?;
        return Ok(web_password_error(StatusCode::CONFLICT, "not_changeable"));
    }
    let request: WebPasswordChangeRequest = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(_) => WebPasswordChangeRequest {
            password: String::new(),
            new_password: String::new(),
            confirmation: String::new(),
        },
    };
    if app.login.limiter.throttled() {
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    let permit = login_check_permit().await;
    let secrets = app.secrets_snapshot();
    let (check, permit) =
        check_with_permit_using_secrets(&app, request.password.clone(), permit, &secrets).await;
    if check == PasswordCheck::Throttled {
        drop(permit);
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    if check == PasswordCheck::Mismatch {
        // 失敗は数え終えている。ほかのログインを止めないよう、印を放してから失敗の遅れを待つ（review/code.md R26）
        drop(permit);
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        tokio::time::sleep(app.login.failure_delay).await;
        return Ok(web_password_error(StatusCode::FORBIDDEN, "wrong_password"));
    }
    let api_token = secrets.api_token().to_owned();
    let session_key = app.login.session_key.clone();
    if let Err(error) = validate_new_web_password(
        &request.new_password,
        &request.confirmation,
        &api_token,
        &session_key,
    ) {
        app.access
            .write(web_password_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::BAD_REQUEST,
            ))
            .await?;
        return Ok(web_password_error(StatusCode::BAD_REQUEST, error));
    }
    // ここから 500 で断る道は、どれも理由をログに出し、`forbidden`/500 の行を残す（review/code.md R27）
    let failed = || {
        web_password_entry(
            &headers,
            Some(caller),
            "forbidden",
            StatusCode::INTERNAL_SERVER_ERROR,
        )
    };
    let password = request.new_password.clone();
    let verifier =
        match joined(tokio::task::spawn_blocking(move || password_verifier(&password)).await) {
            Ok(verifier) => verifier,
            Err(reason) => {
                return Err(refuse_internal(&app, failed(), "web_password.hash", &reason).await)
            }
        };
    let verifier_for_check = verifier.clone();
    let api_token_for_check = api_token.clone();
    let session_key_for_check = session_key.clone();
    let checked = tokio::task::spawn_blocking(move || {
        check_web_password_verifier(Some(&verifier_for_check), &api_token_for_check).is_ok()
            && check_web_session_key_verifier(
                Some(&session_key_for_check),
                &api_token_for_check,
                &verifier_for_check,
            )
            .is_ok()
    })
    .await;
    let collision = match checked {
        Ok(true) => None,
        Ok(false) => Some("collides".to_owned()),
        Err(error) => Some(error.to_string()),
    };
    if let Some(reason) = collision {
        return Err(refuse_internal(&app, failed(), "web_password.collision_check", &reason).await);
    }

    // 順は design D1・data-sensitivity の定めのとおり: 新しい tag で印の行 → `ok` の行 → 書き戻し → 差し替え。
    // 印の行か `ok` の行を書けなければ、何も変えずに 500。書き戻しに落ちたら、差し替えず、打ち消しの行を足して 500
    // （書いた印の行は、使われない tag を持つので通らない）。`ok` の行が無いまま変更が効く期間を作らない（深掘り C5）。
    let mut raw = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut raw);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw);
    let next = SharedSecrets::from_verifier(api_token, &session_key, &verifier);
    let inserted = sqlx::query(
        "INSERT INTO core.web_session (token_sha256, secret_tag, issued_at) VALUES ($1, $2, $3)",
    )
    .bind(sha256(&token))
    .bind(next.tag())
    .bind(app.now())
    .execute(&app.pool)
    .await;
    if let Err(error) = inserted {
        let err = internal_at("web_password.session_insert", error);
        app.access.write(failed()).await?;
        return Err(err);
    }
    app.access
        .write(web_password_entry(
            &headers,
            Some(caller),
            "ok",
            StatusCode::NO_CONTENT,
        ))
        .await?;
    let saved = tokio::task::spawn_blocking(move || {
        crate::service::replace_setting("WEB_PASSWORD_VERIFIER", &verifier)
    })
    .await;
    if let Err(reason) = joined(saved) {
        tracing::warn!(op = "web_password.save", reason = %reason, "合言葉を書き戻せなかった");
        // 打ち消しの行も書けなくても、値は変わっていないことを返す（理由は `write` がログに出す。review/code.md R28）
        let _ = app.access.write(failed()).await;
        return Ok(web_password_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "not_saved",
        ));
    }
    app.replace_secrets(next);
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        set_cookie(&token, COOKIE_MAX_AGE_SECS, app.channel),
    );
    Ok(response)
}

fn internal_error() -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
}

/// `spawn_blocking` の結果から、値か、落ちた理由（秘密を含まない語）を取り出す（review/code.md R30）。
fn joined<T, E: std::fmt::Display>(
    result: Result<Result<T, E>, tokio::task::JoinError>,
) -> Result<T, String> {
    match result {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(error.to_string()),
        Err(error) => Err(error.to_string()),
    }
}

/// 変える口を 500 で断る。理由をログに出し、`forbidden`/500 の行を残す（review/code.md R27・R30）。
/// 行を書けなければ、その失敗（`write` がログに出す）を返す。
async fn refuse_internal(
    app: &App,
    entry: AccessEntry,
    op: &'static str,
    reason: &str,
) -> (StatusCode, String) {
    tracing::warn!(op, reason, "変える求めを 500 で断る");
    match app.access.write(entry).await {
        Ok(()) => internal_error(),
        Err(error) => error,
    }
}

/// `/session` の求めの 1 行。ログインの結果はハンドラが判定した場で書く（D8）。
fn session_entry(
    headers: &HeaderMap,
    caller: Option<Caller>,
    method: &str,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        "/session".into(),
        method.into(),
        outcome,
        status.as_u16(),
    )
}

fn unauthorized() -> (StatusCode, String) {
    (StatusCode::UNAUTHORIZED, "unauthorized".into())
}

fn collector_setup_entry(
    headers: &HeaderMap,
    caller: Option<Caller>,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        "/collector-setup".into(),
        "POST".into(),
        outcome,
        status.as_u16(),
    )
}

fn collector_token_entry(
    headers: &HeaderMap,
    caller: Option<Caller>,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        "/collector-token".into(),
        "POST".into(),
        outcome,
        status.as_u16(),
    )
}

fn generate_collector_token(
    api_token: &str,
    session_key: &str,
    web_password_verifier: &str,
    mut next: impl FnMut() -> [u8; 32],
) -> String {
    loop {
        let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(next());
        if check_web_password_verifier(Some(web_password_verifier), &token).is_ok()
            && check_web_session_key_verifier(Some(&token), api_token, web_password_verifier)
                .is_ok()
            && !token_matches(&token, session_key)
        {
            return token;
        }
    }
}

#[cfg(test)]
pub(crate) fn generate_collector_token_for_test(
    api_token: &str,
    session_key: &str,
    web_password_verifier: &str,
    next: impl FnMut() -> [u8; 32],
) -> String {
    generate_collector_token(api_token, session_key, web_password_verifier, next)
}

/// 本文が JSON と名乗っているか（ログイン・収集アプリの設定・種類の選び直し・衛星の発行の口）。
pub(crate) fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.trim()
                .to_ascii_lowercase()
                .starts_with("application/json")
        })
}

/// パスワードを入れ直す口の前段（D13）。ログインの印 401 → API の合言葉・衛星 403 → JSON でない 415 の順で断り、
/// どの断りも `entry(呼び手, 結果, 状態)` の行を 1 つ残す。通れば画面のログインの呼び手を返す。
pub(crate) async fn gate_json_web_session(
    app: &App,
    headers: &HeaderMap,
    entry: impl Fn(Option<Caller>, &'static str, StatusCode) -> AccessEntry,
) -> Result<Caller, (StatusCode, String)> {
    let caller = gate_web_session(app, headers, &entry).await?;
    if !is_json(headers) {
        app.access
            .write(entry(
                Some(caller),
                "forbidden",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    Ok(caller)
}

/// 本文を持たない口（取り消し・見送る）の前段。ログインの印 401 → API の合言葉・衛星 403 の順で断り、
/// どの断りも `entry(呼び手, 結果, 状態)` の行を 1 つ残す。
pub(crate) async fn gate_web_session(
    app: &App,
    headers: &HeaderMap,
    entry: &impl Fn(Option<Caller>, &'static str, StatusCode) -> AccessEntry,
) -> Result<Caller, (StatusCode, String)> {
    let caller = match crate::decided(app, headers).await {
        crate::Authn::Decided(caller) => caller,
        crate::Authn::LookupFailed => {
            // 判定の照会が DB で落ちた。この口は読み出しの記録の middleware を通らないので、書ければ行を残す
            // （DB が落ちていれば書けない。書けなくても 500 で返す。review/code.md R12）
            let _ = app
                .access
                .write(entry(None, "forbidden", StatusCode::INTERNAL_SERVER_ERROR))
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()));
        }
    };
    let Some(caller) = caller else {
        app.access
            .write(entry(None, "unauthorized", StatusCode::UNAUTHORIZED))
            .await?;
        return Err((StatusCode::UNAUTHORIZED, "unauthorized".into()));
    };
    if caller != Caller::WebSession {
        app.access
            .write(entry(Some(caller), "forbidden", StatusCode::FORBIDDEN))
            .await?;
        return Err((StatusCode::FORBIDDEN, "forbidden".into()));
    }
    Ok(caller)
}

/// 求めが取り消されても走り切る task で通す（失敗の数えを落とさない）。task が終わらなければ 500。
pub(crate) async fn run_through<T: Send + 'static>(
    op: &'static str,
    fut: impl std::future::Future<Output = T> + Send + 'static,
) -> Result<T, (StatusCode, String)> {
    tokio::spawn(fut).await.map_err(|_| {
        tracing::error!(
            kind = "join",
            op = op,
            "照合から記録までの task が終わらなかった"
        );
        (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
    })
}

/// 収集アプリの資格情報を、画面の有効なログインに一度だけ返す。
#[utoipa::path(post, path = "/collector-setup", request_body = LoginRequest,
    responses((status = 200, body = CollectorSetupResponse),
              (status = 401), (status = 403, body = CollectorSetupError), (status = 415), (status = 429)))]
pub async fn collector_setup_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let caller = match crate::decided(&app, &headers).await {
        crate::Authn::Decided(caller) => caller,
        crate::Authn::LookupFailed => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    };
    let Some(caller) = caller else {
        app.access
            .write(collector_setup_entry(
                &headers,
                None,
                "unauthorized",
                StatusCode::UNAUTHORIZED,
            ))
            .await?;
        return Err(unauthorized());
    };
    if caller != Caller::WebSession {
        app.access
            .write(collector_setup_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        return Err((StatusCode::FORBIDDEN, "forbidden".into()));
    }
    // ログインの口と同じく JSON だけを受ける（よそのサイトの単純な text/plain の送信を受けない。review/code.md R40）
    if !is_json(&headers) {
        app.access
            .write(collector_setup_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    run_to_completion(collector_setup_checked(app, headers, caller, body)).await
}

/// 収集アプリの共有の値を差し替える。画面のログインの印はそのまま使える。
#[utoipa::path(post, path = "/collector-token", request_body = LoginRequest,
    responses((status = 200, body = CollectorSetupResponse),
              (status = 401), (status = 403, body = CollectorTokenChangeError),
              (status = 409, body = CollectorTokenChangeError), (status = 415),
              (status = 429), (status = 500, body = CollectorTokenChangeError)))]
pub async fn collector_token_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let caller = match crate::decided(&app, &headers).await {
        crate::Authn::Decided(caller) => caller,
        crate::Authn::LookupFailed => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    };
    let Some(caller) = caller else {
        app.access
            .write(collector_token_entry(
                &headers,
                None,
                "unauthorized",
                StatusCode::UNAUTHORIZED,
            ))
            .await?;
        return Err(unauthorized());
    };
    if caller != Caller::WebSession {
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        return Err((StatusCode::FORBIDDEN, "forbidden".into()));
    }
    if !is_json(&headers) {
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    if std::env::var_os("ASHIATO_SERVICE_MODE").is_none()
        || std::env::var_os("ASHIATO_SETTINGS_PATH").is_none()
    {
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::CONFLICT,
            ))
            .await?;
        return Ok((
            StatusCode::CONFLICT,
            Json(CollectorTokenChangeError {
                error: "not_changeable",
            }),
        )
            .into_response());
    }
    run_to_completion(collector_token_post_checked(app, headers, caller, body)).await
}

async fn collector_token_post_checked(
    app: App,
    headers: HeaderMap,
    caller: Caller,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    if app.login.limiter.throttled() {
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    let permit = login_check_permit().await;
    let secrets = app.secrets_snapshot();
    let (check, permit) =
        check_with_permit_using_secrets(&app, given_password(&body), permit, &secrets).await;
    if check == PasswordCheck::Throttled {
        drop(permit);
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    if check == PasswordCheck::Mismatch {
        // 失敗は数え終えている。ほかのログインを止めないよう、印を放してから失敗の遅れを待つ（review/code.md R26）
        drop(permit);
        app.access
            .write(collector_token_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        tokio::time::sleep(app.login.failure_delay).await;
        return Ok((
            StatusCode::FORBIDDEN,
            Json(CollectorTokenChangeError {
                error: "wrong_password",
            }),
        )
            .into_response());
    }

    let api_token = secrets.api_token().to_owned();
    let session_key = app.login.session_key.clone();
    let password = match &secrets.web_password {
        WebPassword::Verifier(verifier) => verifier.clone(),
        WebPassword::Plain(password) => password.clone(),
    };
    let plain = matches!(&secrets.web_password, WebPassword::Plain(_));
    // ここから 500 で断る道は、どれも理由をログに出し、`forbidden`/500 の行を残す（review/code.md R27）
    let failed = || {
        collector_token_entry(
            &headers,
            Some(caller),
            "forbidden",
            StatusCode::INTERNAL_SERVER_ERROR,
        )
    };
    let generated = tokio::task::spawn_blocking(move || {
        let verifier = if plain {
            password_verifier(&password)
        } else {
            Ok(password)
        }?;
        Ok::<_, argon2::password_hash::Error>(generate_collector_token(
            &api_token,
            &session_key,
            &verifier,
            || {
                let mut raw = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut raw);
                raw
            },
        ))
    })
    .await;
    let token = match joined(generated) {
        Ok(token) => token,
        Err(reason) => {
            return Err(refuse_internal(&app, failed(), "collector_token.generate", &reason).await)
        }
    };
    // 順は design D1・data-sensitivity の定めのとおり: `ok` の行 → 書き戻し → 差し替え。
    // `ok` の行を書けなければ、何も変えずに 500。書き戻しに落ちたら、差し替えず、打ち消しの行を足して 500（深掘り C5）。
    app.access
        .write(collector_token_entry(
            &headers,
            Some(caller),
            "ok",
            StatusCode::OK,
        ))
        .await?;
    let token_for_write = token.clone();
    let saved = tokio::task::spawn_blocking(move || {
        crate::service::replace_setting("API_TOKEN", &token_for_write)
    })
    .await;
    if let Err(reason) = joined(saved) {
        tracing::warn!(op = "collector_token.save", reason = %reason, "収集アプリの値を書き戻せなかった");
        // 打ち消しの行も書けなくても、値は変わっていないことを返す（理由は `write` がログに出す。review/code.md R28）
        let _ = app.access.write(failed()).await;
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(CollectorTokenChangeError { error: "not_saved" }),
        )
            .into_response());
    }
    app.replace_secrets(secrets.with_api_token(token.clone()));
    Ok(Json(CollectorSetupResponse { token }).into_response())
}

/// 照合が要る求めを、照合から行を書いて答えるまで、求めが取り消されても走り切る task で通す（review/code.md R1）。
/// 取り消された求めの照合も失敗に数えるので、その行も残す（data-sensitivity「1 件ごとに 1 行」）。
async fn run_to_completion(
    work: impl std::future::Future<Output = Result<Response, (StatusCode, String)>> + Send + 'static,
) -> Result<Response, (StatusCode, String)> {
    run_through("login.check", work).await?
}

/// 資格情報の口の、照合から後（`collector_setup_post` が `run_to_completion` で通す）。
async fn collector_setup_checked(
    app: App,
    headers: HeaderMap,
    caller: Caller,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let (check, secrets) = check_given_password_with_current_secrets(&app, body).await;
    if check == PasswordCheck::Throttled {
        app.access
            .write(collector_setup_entry(
                &headers,
                Some(caller),
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    if check == PasswordCheck::Mismatch {
        app.access
            .write(collector_setup_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        tokio::time::sleep(app.login.failure_delay).await;
        return Ok((
            StatusCode::FORBIDDEN,
            Json(CollectorSetupError {
                error: "wrong_password",
            }),
        )
            .into_response());
    }
    app.access
        .write(collector_setup_entry(
            &headers,
            Some(caller),
            "ok",
            StatusCode::OK,
        ))
        .await?;
    Ok(Json(CollectorSetupResponse {
        token: secrets.api_token().to_owned(),
    })
    .into_response())
}

/// 合言葉の照合の結果。ログインの口と資格情報を返す口が共に使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PasswordCheck {
    /// 失敗が多いので照合せず断る（失敗には数えない）。
    Throttled,
    Match,
    Mismatch,
}

/// 求めの本文から入れられた合言葉を取る。無い・読めないときは空。
fn given_password(body: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("password")
                .and_then(|p| p.as_str().map(str::to_owned))
        })
        .unwrap_or_default()
}

/// 入れられた合言葉を、2 つの口で同じ道に通して照合する（CH15 design D1）。
/// 断る数の判定から失敗の数え上げまでを 1 つずつ通す。照合を blocking の側へ逃がしても、
/// 数え上げより先に照合が並んで上限をすり抜けないように（review R23）。
#[allow(dead_code)]
///
/// 照合が通ったときだけ、1 つずつの印（`LOGIN_CHECK`）を返す。呼び出し元は**書き込みの commit まで印を持つ**
/// （画面のパスワードの差し替えも同じ印を取るので、照合と commit の間に差し替えが終わらない。古いパスワードで
/// 承認・発行・選び直しが通らない。review/code.md R13）。断ったときは印を返さない（失敗の遅れの間ほかの照合を止めない。R26）。
pub(crate) async fn check_given_password(
    app: &App,
    body: Bytes,
) -> (PasswordCheck, Option<LoginCheckPermit>) {
    if app.login.limiter.throttled() {
        return (PasswordCheck::Throttled, None);
    }
    let given = given_password(&body);
    drop(body);
    #[cfg(test)]
    app.login.check_waiting.notify_waiters();
    let permit = login_check_permit().await;
    let secrets = app.secrets_snapshot();
    let (check, permit) = check_with_permit_using_secrets(app, given, permit, &secrets).await;
    match check {
        PasswordCheck::Match => (check, permit),
        PasswordCheck::Mismatch | PasswordCheck::Throttled => (check, None),
    }
}

async fn check_given_password_with_current_secrets(
    app: &App,
    body: Bytes,
) -> (PasswordCheck, SharedSecrets) {
    if app.login.limiter.throttled() {
        return (PasswordCheck::Throttled, app.secrets_snapshot());
    }
    let given = given_password(&body);
    drop(body);
    #[cfg(test)]
    app.login.check_waiting.notify_waiters();
    let permit = login_check_permit().await;
    let secrets = app.secrets_snapshot();
    let (check, _permit) = check_with_permit_using_secrets(app, given, permit, &secrets).await;
    (check, secrets)
}

/// 1 つずつの印を持った後の照合（`check_given_password` から。試験は印を先に取ってから直に呼ぶ。review/code.md R17）。
#[allow(dead_code)]
pub(crate) async fn check_with_permit(
    app: &App,
    given: String,
    permit: LoginCheckPermit,
) -> PasswordCheck {
    let secrets = app.secrets_snapshot();
    check_with_permit_using_secrets(app, given, permit, &secrets)
        .await
        .0
}

/// 照合する。返す印は、照合が通ったときに呼び出し元が差し替えの終わりまで持つためのもの（R14）。
/// blocking task が走らずに終わった（ランタイムの終わりで取り消された）ときは印が既に放されているので `None`。
async fn check_with_permit_using_secrets(
    app: &App,
    given: String,
    permit: LoginCheckPermit,
    secrets: &SharedSecrets,
) -> (PasswordCheck, Option<LoginCheckPermit>) {
    // 印を待つ間に上限に届いたかもしれないので、印を持ってから数え直す
    if app.login.limiter.throttled() {
        return (PasswordCheck::Throttled, Some(permit));
    }
    // 空は照合せず失敗に数える（照らす形の `accepts` は空を自分では断らず、Argon2id を回してしまう）
    if given.is_empty() {
        app.login.limiter.record_failure();
        return (PasswordCheck::Mismatch, Some(permit));
    }
    // Argon2id の照合は CPU を数十ミリ秒使うので、async の worker を塞がないよう blocking の側で行う（ST55 review R23）。
    // 印と数え上げは blocking task に所有ごと渡し、失敗を数えてから印を返す（review R78・ST59 R12・R21）。
    // 呼び出し元の future が await の途中で捨てられても、task は最後まで走り、数えた後で印を放す。
    // 照合の panic も task の中で失敗に数える（R19）。
    let secrets = secrets.clone();
    let limiter = app.login.limiter.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let accepted =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| secrets.accepts(&given)))
                .unwrap_or(false);
        if !accepted {
            limiter.record_failure();
        }
        (accepted, permit)
    })
    .await;
    match joined {
        Ok((true, permit)) => (PasswordCheck::Match, Some(permit)),
        Ok((false, permit)) => (PasswordCheck::Mismatch, Some(permit)),
        // task が走らずに取り消された（ランタイムの終わり）。照合していないので失敗に数える
        Err(_) => {
            app.login.limiter.record_failure();
            (PasswordCheck::Mismatch, None)
        }
    }
}

/// 試験が数え上げの数を読む口（R21: 照合の future を捨てても、印が放される前に数えたことを確かめる）。
#[cfg(test)]
pub(crate) fn recorded_failures_for_test(app: &App) -> usize {
    let mut q = app
        .login
        .limiter
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    LoginLimiter::recent(&mut q, Instant::now())
}

/// ログイン。**画面の合言葉そのものを資格情報として要求する**（`authorize()` は通さない）。
#[utoipa::path(post, path = "/session", request_body = LoginRequest,
    responses((status = 204), (status = 401), (status = 415), (status = 429)))]
pub async fn session_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    if !is_json(&headers) {
        app.access
            .write(session_entry(
                &headers,
                None,
                "POST",
                "login_failed",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    run_to_completion(session_post_checked(app, headers, body)).await
}

/// ログインの口の、照合から後（`session_post` が `run_to_completion` で通す）。
async fn session_post_checked(
    app: App,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let (check, secrets) = check_given_password_with_current_secrets(&app, body).await;
    if check == PasswordCheck::Throttled {
        tracing::warn!(kind = "login_throttled", "ログインの失敗が多いので断る");
        app.access
            .write(session_entry(
                &headers,
                None,
                "POST",
                "login_throttled",
                StatusCode::TOO_MANY_REQUESTS,
            ))
            .await?;
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
    }
    if check == PasswordCheck::Mismatch {
        tracing::warn!(kind = "login_failed", "ログインの合言葉が一致しない");
        app.access
            .write(session_entry(
                &headers,
                None,
                "POST",
                "login_failed",
                StatusCode::UNAUTHORIZED,
            ))
            .await?;
        tokio::time::sleep(app.login.failure_delay).await;
        return Err(unauthorized());
    }
    let mut raw = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut raw);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw);
    #[cfg(test)]
    app.login.wait_before_cookie_insert_for_test().await;
    let inserted = sqlx::query(
        "INSERT INTO core.web_session (token_sha256, secret_tag, issued_at) VALUES ($1, $2, $3)",
    )
    .bind(sha256(&token))
    .bind(secrets.tag())
    .bind(app.now())
    .execute(&app.pool)
    .await;
    if let Err(e) = inserted {
        let err = internal_at("session.insert", e);
        // 印を渡せなかったログインも 1 行残す（D8。final review R8）。書けなくても 500 のまま
        app.access
            .write(session_entry(
                &headers,
                None,
                "POST",
                "login_failed",
                StatusCode::INTERNAL_SERVER_ERROR,
            ))
            .await?;
        return Err(err);
    }
    // 書けなければ印を渡さない（渡さない印は使えない）
    app.access
        .write(session_entry(
            &headers,
            None,
            "POST",
            "login_ok",
            StatusCode::NO_CONTENT,
        ))
        .await?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        set_cookie(&token, COOKIE_MAX_AGE_SECS, app.channel),
    );
    Ok(res)
}

/// ログアウト。印が無くても 204。行は消さず `revoked_at` を付ける。
#[utoipa::path(delete, path = "/session", responses((status = 204)))]
pub async fn session_delete(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let caller = if session_valid(&app, &headers)
        .await
        .map_err(|e| internal_at("session.lookup", e))?
    {
        Some(Caller::WebSession)
    } else {
        None
    };
    app.access
        .write(session_entry(
            &headers,
            caller,
            "DELETE",
            "logout",
            StatusCode::NO_CONTENT,
        ))
        .await?;
    if let Some(token) = cookie_token(&headers, app.channel) {
        sqlx::query(
            "UPDATE core.web_session SET revoked_at = $2
              WHERE token_sha256 = $1 AND revoked_at IS NULL",
        )
        .bind(sha256(token))
        .bind(app.now())
        .execute(&app.pool)
        .await
        .map_err(|e| internal_at("session.revoke", e))?;
    }
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut()
        .append(header::SET_COOKIE, set_cookie("", 0, app.channel));
    Ok(res)
}

/// ログインの状態。画面の印で認められれば、その種類を返す。API の合言葉と衛星の資格情報では 403。
#[utoipa::path(get, path = "/session",
    responses((status = 200, body = SessionState), (status = 401),
        (status = 403, description = "API の合言葉では通らない")))]
pub async fn session_get(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<Json<SessionState>, (StatusCode, String)> {
    let caller = match crate::authorize(&app, &headers).await {
        Ok(c) => c,
        Err(e) => {
            // 衛星の求めは 403。middleware を通らない口なのでここで同じ行を書く（D8）
            if e.0 == StatusCode::FORBIDDEN {
                if let crate::Authn::Decided(Some(c @ Caller::Satellite { .. })) =
                    crate::decided(&app, &headers).await
                {
                    app.access
                        .write(session_entry(
                            &headers,
                            Some(c),
                            "GET",
                            "forbidden",
                            StatusCode::FORBIDDEN,
                        ))
                        .await?;
                }
            }
            // 401 も残す（画面は起動時に必ずここを引く）。判定そのものの失敗（500）は書かない
            if e.0 == StatusCode::UNAUTHORIZED {
                app.access
                    .write(session_entry(
                        &headers,
                        None,
                        "GET",
                        "unauthorized",
                        StatusCode::UNAUTHORIZED,
                    ))
                    .await?;
            }
            return Err(e);
        }
    };
    // 種類が増えたらここで止まるよう、`_` の無い match にする（design D6）
    match caller {
        // API の合言葉ではログインの状態も読めない（design D12（仮））。
        // 衛星は authorize が先に 403 で返すので届かないが、届いても同じく断る
        Caller::ApiToken | Caller::Satellite { .. } => {
            app.access
                .write(session_entry(
                    &headers,
                    Some(caller),
                    "GET",
                    "forbidden",
                    StatusCode::FORBIDDEN,
                ))
                .await?;
            return Err((StatusCode::FORBIDDEN, "forbidden".into()));
        }
        Caller::WebSession => {}
    }
    app.access
        .write(session_entry(
            &headers,
            Some(caller),
            "GET",
            "ok",
            StatusCode::OK,
        ))
        .await?;
    Ok(Json(SessionState {
        credential: caller.as_str().into(),
    }))
}

/// 仮決めの値（D17 の窓と待ち・D18 の cookie の寿命）を固定する（code-verify R15）。
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn login_limiter_window_is_60_seconds() {
        let limiter = LoginLimiter::default();
        let t0 = Instant::now();
        for _ in 0..THROTTLE_MAX_FAILURES {
            limiter.record_failure_at(t0);
        }
        assert!(limiter.throttled_at(t0 + Duration::from_secs(59)));
        assert!(!limiter.throttled_at(t0 + Duration::from_secs(60)));
    }

    #[test]
    fn login_failure_delay_default_is_1_second() {
        assert_eq!(
            WebLogin::new("session-key", "p", 0).failure_delay,
            Duration::from_secs(1)
        );
    }

    #[test]
    fn cookie_max_age_is_400_days() {
        assert_eq!(COOKIE_MAX_AGE_SECS, 34_560_000);
    }

    #[test]
    fn session_max_age_days_unset_is_never() {
        assert_eq!(session_max_age_days(None).unwrap(), 0);
        assert_eq!(session_max_age_days(Some(" 30 ")).unwrap(), 30);
        assert!(session_max_age_days(Some("30d")).is_err());
    }
}
