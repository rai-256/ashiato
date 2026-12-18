use sha2::{Digest as _, Sha256};

/// 携帯が恒久的に捨てる拒否理由。Sender.kt の PERMANENT_ERRORS と同期する。
pub const PERMANENT_ERRORS: [&str; 6] = [
    "malformed",
    "unknown_origin",
    "invalid_raw",
    "missing_device_id",
    "empty_external_id",
    "id_reused",
];

pub fn content_hash(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}

pub(crate) fn should_record_rejection(reason: Option<&str>) -> bool {
    reason.is_some_and(|reason| !PERMANENT_ERRORS.contains(&reason))
}

fn should_record_for_endpoint(endpoint: &str, accepted: bool, reason: Option<&str>) -> bool {
    accepted || endpoint != "ingest" || should_record_rejection(reason)
}

/// 控えの表に触れるか。記録を携帯が捨てる理由で拒否したときは、控えない代わりに、同じ記録の前の控え
/// （恒久でない理由で拒否したときのもの）を消す。携帯はその記録を捨てて二度と送らないので、残すと
/// その端末が `まだ（断った記録が残っている）` のままになる（review/code.md R42）。
fn touches_rejected_item(endpoint: &str, accepted: bool, reason: Option<&str>) -> bool {
    should_record_for_endpoint(endpoint, accepted, reason) || endpoint == "ingest"
}

/// 控えに書く端末の文字列。PostgreSQL の text は NUL を持てないので U+FFFD に置き換える。NUL のまま書くと
/// INSERT が落ち、束の全体が 500 になって携帯の送信がその束で止まり続ける（review/code.md R37）。
fn text_for_row(value: Option<&serde_json::Value>) -> String {
    value
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .replace('\0', "\u{FFFD}")
}

/// 端末が作った時刻を持つ欄（design の rejected_item: 記録は出来事の時刻、生存信号は `emitted_at`、
/// 破棄の報告は `created_at`、原本の欠けの報告は `noticed_at`）。
fn device_time_field(endpoint: &str) -> Option<&'static str> {
    match endpoint {
        "ingest" => Some("event_time"),
        "heartbeat" => Some("emitted_at"),
        "drops" => Some("created_at"),
        "media_missing" => Some("noticed_at"),
        _ => None,
    }
}

fn device_time(endpoint: &str, item: &serde_json::Value) -> Option<chrono::DateTime<chrono::Utc>> {
    item.get(device_time_field(endpoint)?)
        .and_then(|v| v.as_str())
        .and_then(|v| v.parse::<chrono::DateTime<chrono::Utc>>().ok())
}

pub(crate) fn item_content_key(item: &serde_json::Value) -> String {
    if let Some(id) = item
        .get("id")
        .and_then(|value| value.as_str())
        .and_then(|value| value.parse::<uuid::Uuid>().ok())
    {
        return id.to_string();
    }
    content_hash(&canonical_json(item))
}

fn canonical_json(value: &serde_json::Value) -> String {
    fn normalize(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Object(object) => serde_json::Value::Object(
                object
                    .iter()
                    .map(|(key, value)| (key.clone(), normalize(value)))
                    .collect(),
            ),
            serde_json::Value::Array(values) => {
                serde_json::Value::Array(values.iter().map(normalize).collect())
            }
            _ => value.clone(),
        }
    }
    serde_json::to_string(&normalize(value)).expect("JSON の正規化は失敗しない")
}

pub async fn track(
    pool: &sqlx::PgPool,
    endpoint: &str,
    item: &serde_json::Value,
    accepted: bool,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    if !touches_rejected_item(endpoint, accepted, reason) {
        return Ok(());
    }
    let Some(_user_id) = item
        .get("user_id")
        .and_then(|v| v.as_str())
        .and_then(|v| v.parse::<uuid::Uuid>().ok())
    else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    track_in_tx(&mut tx, endpoint, item, accepted, reason).await?;
    tx.commit().await
}

pub(crate) async fn track_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    endpoint: &str,
    item: &serde_json::Value,
    accepted: bool,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    if !touches_rejected_item(endpoint, accepted, reason) {
        return Ok(());
    }
    let Some(user_id) = item
        .get("user_id")
        .and_then(|v| v.as_str())
        .and_then(|v| v.parse::<uuid::Uuid>().ok())
    else {
        return Ok(());
    };
    let key = item_content_key(item);
    if accepted || !should_record_for_endpoint(endpoint, accepted, reason) {
        sqlx::query(
            "DELETE FROM core.rejected_item WHERE endpoint=$1 AND user_id=$2 AND content_hash=$3",
        )
        .bind(endpoint)
        .bind(user_id)
        .bind(key)
        .execute(&mut **tx)
        .await?;
    } else {
        let reason = reason.unwrap_or("unknown");
        sqlx::query(
            "INSERT INTO core.rejected_item
               (endpoint,user_id,device_id,logical_source,sent_id,content_hash,
                device_created_at,reason)
             VALUES ($1,$2,NULLIF($3,''),NULLIF($4,''),$5,$6,$7,$8)
             ON CONFLICT (endpoint,user_id,content_hash) DO UPDATE SET
               device_id=excluded.device_id, logical_source=excluded.logical_source,
               sent_id=excluded.sent_id, device_created_at=excluded.device_created_at,
               reason=excluded.reason, last_rejected_at=now(),
               rejection_count=core.rejected_item.rejection_count+1",
        )
        .bind(endpoint)
        .bind(user_id)
        .bind(text_for_row(item.get("device_id")))
        .bind(text_for_row(item.get("logical_source")))
        .bind(
            item.get("id")
                .and_then(|v| v.as_str())
                .and_then(|v| v.parse::<uuid::Uuid>().ok()),
        )
        .bind(key)
        .bind(device_time(endpoint, item))
        .bind(reason)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    // Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま
    fn st64_rejected_content_hash_is_stable() {
        assert_eq!(content_hash("{}"), content_hash("{}"));
        assert_ne!(content_hash("{}"), content_hash("{\"x\":1}"));
    }

    #[test]
    fn readable_ids_are_distinct_keys() {
        let a = serde_json::json!({"id":"00000000-0000-0000-0000-000000000001", "raw":"same"});
        let b = serde_json::json!({"id":"00000000-0000-0000-0000-000000000002", "raw":"same"});
        assert_ne!(item_content_key(&a), item_content_key(&b));
    }

    #[test]
    fn device_time_reads_each_endpoints_own_field() {
        let item = serde_json::json!({
            "event_time": "2026-06-01T02:00:00Z",
            "emitted_at": "2026-06-01T03:00:00Z",
            "created_at": "2026-06-01T04:00:00Z",
            "noticed_at": "2026-06-01T05:00:00Z",
        });
        let at = |s: &str| s.parse::<chrono::DateTime<chrono::Utc>>().unwrap();
        assert_eq!(
            device_time("ingest", &item),
            Some(at("2026-06-01T02:00:00Z"))
        );
        assert_eq!(
            device_time("heartbeat", &item),
            Some(at("2026-06-01T03:00:00Z"))
        );
        assert_eq!(
            device_time("drops", &item),
            Some(at("2026-06-01T04:00:00Z"))
        );
        assert_eq!(
            device_time("media_missing", &item),
            Some(at("2026-06-01T05:00:00Z"))
        );
        assert_eq!(
            device_time("ingest", &serde_json::json!({"event_time": "x"})),
            None
        );
    }

    #[test]
    fn auxiliary_endpoints_record_permanent_reasons() {
        assert!(should_record_for_endpoint(
            "heartbeat",
            false,
            Some("malformed")
        ));
        assert!(should_record_for_endpoint(
            "drops",
            false,
            Some("id_reused")
        ));
        assert!(should_record_for_endpoint(
            "media_missing",
            false,
            Some("invalid_raw")
        ));
        assert!(!should_record_for_endpoint(
            "ingest",
            false,
            Some("malformed")
        ));
    }
}
