// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星の宣言と承認の状態（ST38 / design D4・D7・D8）。
//!
//! 宣言は集まりで置き換え、差だけを行にする。行は消さない（外す・取り消すは時刻と理由を足すだけ）。
//! 今の状態は行の状態で決め、時刻は比べない（時計が戻っても取り消しが効く）。

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

/// いまの利用者（1 人）の番号。既存の表・移行と同じ値を入れる（FR-29）。
const USER_ID: Uuid = Uuid::nil();

/// 宣言の向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Read,
    Write,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

/// 宣言した種類 1 つ（種類の名前・向き・書くときの分類）の今の状態。
#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct KindState {
    /// 種類の名前（`GET /kinds` の名前）。
    pub kind: String,
    /// `read`（読む）か `write`（書く）。
    pub direction: String,
    /// `approved`（承認済み）・`pending`（承認待ち）・`dismissed`（本人が見送った）。
    pub state: String,
}

/// 本文を読んだだけの宣言（種類の名前はまだ登録簿と突き合わせていない）。
#[derive(Debug, PartialEq, Eq)]
pub struct Declared {
    read: Vec<String>,
    write: Vec<(String, String)>,
}

/// 宣言の断り。
#[derive(Debug, PartialEq, Eq)]
pub enum DeclareError {
    InvalidBody,
    UnknownKind,
    InvalidOrigin,
    /// 最初の 2 つの AI（宣言の行を持たない。D8）。
    Builtin,
    /// 外された衛星か、いない衛星。
    Gone,
    Db(String),
}

impl From<sqlx::Error> for DeclareError {
    fn from(e: sqlx::Error) -> Self {
        let code = e
            .as_database_error()
            .and_then(|d| d.code())
            .map(|c| c.into_owned())
            .unwrap_or_else(|| "unknown".into());
        Self::Db(code)
    }
}

/// 向きごとの項目の数の上限。種類は 17 個なので、これを超える本文は集まりとして成り立たない（重なりの走査を短く保つ）。
const MAX_ITEMS: usize = 64;

const ORIGINS: [&str; 3] = ["collected", "authored", "derived"];

/// 本文を形で読む。形が合わなければ `InvalidBody`。名前と分類の検査は [`replace`] が登録簿を見て行う。
pub fn parse(body: &[u8]) -> Result<Declared, DeclareError> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| DeclareError::InvalidBody)?;
    let object = value.as_object().ok_or(DeclareError::InvalidBody)?;
    if object.keys().any(|k| k != "read" && k != "write") {
        return Err(DeclareError::InvalidBody);
    }
    let mut read: Vec<String> = Vec::new();
    if let Some(items) = object.get("read") {
        let items = items.as_array().ok_or(DeclareError::InvalidBody)?;
        if items.len() > MAX_ITEMS {
            return Err(DeclareError::InvalidBody);
        }
        for item in items {
            let name = item.as_str().ok_or(DeclareError::InvalidBody)?;
            if !read.iter().any(|r| r == name) {
                read.push(name.to_owned());
            }
        }
    }
    let mut write: Vec<(String, String)> = Vec::new();
    if let Some(items) = object.get("write") {
        let items = items.as_array().ok_or(DeclareError::InvalidBody)?;
        if items.len() > MAX_ITEMS {
            return Err(DeclareError::InvalidBody);
        }
        for item in items {
            let entry = item.as_object().ok_or(DeclareError::InvalidBody)?;
            if entry.len() != 2 {
                return Err(DeclareError::InvalidBody);
            }
            let kind = entry
                .get("kind")
                .and_then(|v| v.as_str())
                .ok_or(DeclareError::InvalidBody)?;
            let origin = entry
                .get("origin")
                .and_then(|v| v.as_str())
                .ok_or(DeclareError::InvalidBody)?;
            match write.iter().find(|(k, _)| k == kind) {
                Some((_, o)) if o == origin => {}
                // 同じ種類の書くを違う分類で 2 回は、1 つの集まりにならない
                Some(_) => return Err(DeclareError::InvalidBody),
                None => write.push((kind.to_owned(), origin.to_owned())),
            }
        }
    }
    Ok(Declared { read, write })
}

/// 衛星 `satellite` の宣言を `declared` の集まりに置き換え、置き換えた後の状態を返す（D7）。
/// 衛星の行を `FOR UPDATE` で押さえ、同じまとまりで書く。落ちたら何も変えない。
pub async fn replace(
    pool: &PgPool,
    satellite: Uuid,
    declared: &Declared,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<KindState>, DeclareError> {
    let mut tx = pool.begin().await?;
    let row: Option<(bool, Option<chrono::DateTime<chrono::Utc>>)> =
        sqlx::query_as("SELECT builtin, removed_at FROM core.satellite WHERE id = $1 FOR UPDATE")
            .bind(satellite)
            .fetch_optional(&mut *tx)
            .await?;
    match row {
        None | Some((_, Some(_))) => return Err(DeclareError::Gone),
        Some((true, _)) => return Err(DeclareError::Builtin),
        Some((false, None)) => {}
    }

    // 名前は登録簿から。宣言が名指しできるのは `unclassified` を除く本体の種類
    let known: Vec<(i16, String)> =
        sqlx::query_as("SELECT id, name FROM core.data_kind WHERE name <> 'unclassified'")
            .fetch_all(&mut *tx)
            .await?;
    let id_of = |name: &str| known.iter().find(|(_, n)| n == name).map(|(id, _)| *id);
    let mut wanted: Vec<(i16, Direction, Option<String>)> = Vec::new();
    for name in &declared.read {
        wanted.push((
            id_of(name).ok_or(DeclareError::UnknownKind)?,
            Direction::Read,
            None,
        ));
    }
    let mut writes = Vec::new();
    for (name, origin) in &declared.write {
        writes.push((id_of(name).ok_or(DeclareError::UnknownKind)?, origin));
    }
    for (id, origin) in writes {
        if !ORIGINS.contains(&origin.as_str()) {
            return Err(DeclareError::InvalidOrigin);
        }
        wanted.push((id, Direction::Write, Some(origin.clone())));
    }

    // 外す（本文に無い・書く分類が違う）。その種類と向きの生きた承認も取り消す
    let live: Vec<(Uuid, i16, String, Option<String>)> = sqlx::query_as(
        "SELECT id, kind_id, direction, origin FROM core.satellite_declaration
          WHERE satellite_id = $1 AND withdrawn_at IS NULL",
    )
    .bind(satellite)
    .fetch_all(&mut *tx)
    .await?;
    let same = |w: &(i16, Direction, Option<String>), l: &(Uuid, i16, String, Option<String>)| {
        w.0 == l.1 && w.1.as_str() == l.2 && w.2 == l.3
    };
    for l in &live {
        if wanted.iter().any(|w| same(w, l)) {
            continue;
        }
        sqlx::query(
            "UPDATE core.satellite_declaration SET withdrawn_at = $2, withdrawn_reason = 'undeclared'
              WHERE id = $1",
        )
        .bind(l.0)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE core.satellite_approval SET revoked_at = $4, revoked_reason = 'undeclared'
              WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3 AND revoked_at IS NULL",
        )
        .bind(satellite)
        .bind(l.1)
        .bind(&l.2)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    // 足す（本文にあって生きた宣言に無い）。承認待ちで始まる
    for w in &wanted {
        if live.iter().any(|l| same(w, l)) {
            continue;
        }
        sqlx::query(
            "INSERT INTO core.satellite_declaration
               (id, user_id, satellite_id, kind_id, direction, origin, declared_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(USER_ID)
        .bind(satellite)
        .bind(w.0)
        .bind(w.1.as_str())
        .bind(&w.2)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    let states = states_in(&mut tx, satellite).await?;
    tx.commit().await?;
    Ok(states)
}

/// 衛星 `satellite` の生きた宣言ごとの状態（種類の番号・向きの順）。
/// 生きた承認がある → `approved` / 無く、見送りの印がある → `dismissed` / どちらも無い → `pending`（D4）。
pub async fn states(pool: &PgPool, satellite: Uuid) -> Result<Vec<KindState>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    states_in(&mut conn, satellite).await
}

async fn states_in(
    conn: &mut sqlx::PgConnection,
    satellite: Uuid,
) -> Result<Vec<KindState>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT k.name, d.direction,
                CASE WHEN EXISTS (SELECT 1 FROM core.satellite_approval a
                                   WHERE a.satellite_id = d.satellite_id AND a.kind_id = d.kind_id
                                     AND a.direction = d.direction AND a.revoked_at IS NULL)
                     THEN 'approved'
                     WHEN d.dismissed_at IS NOT NULL THEN 'dismissed'
                     ELSE 'pending' END
           FROM core.satellite_declaration d JOIN core.data_kind k ON k.id = d.kind_id
          WHERE d.satellite_id = $1 AND d.withdrawn_at IS NULL
          ORDER BY k.id, d.direction",
    )
    .bind(satellite)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(kind, direction, state)| KindState {
            kind,
            direction,
            state,
        })
        .collect())
}
