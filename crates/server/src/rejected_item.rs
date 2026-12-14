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

pub(crate) fn item_content_key(item: &serde_json::Value) -> String {
    match item.get("raw").and_then(|value| value.as_str()) {
        Some(raw) if !raw.is_empty() => content_hash(raw),
        _ => content_hash(&item.to_string()),
    }
}

pub async fn track(
    pool: &sqlx::PgPool,
    endpoint: &str,
    item: &serde_json::Value,
    accepted: bool,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    if !accepted && !should_record_rejection(reason) {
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
    let mut tx = pool.begin().await?;
    if accepted {
        sqlx::query(
            "DELETE FROM core.rejected_item WHERE endpoint=$1 AND user_id=$2 AND content_hash=$3",
        )
        .bind(endpoint)
        .bind(user_id)
        .bind(key)
        .execute(&mut *tx)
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
        .bind(
            item.get("device_id")
                .and_then(|v| v.as_str())
                .unwrap_or_default(),
        )
        .bind(
            item.get("logical_source")
                .and_then(|v| v.as_str())
                .unwrap_or_default(),
        )
        .bind(
            item.get("id")
                .and_then(|v| v.as_str())
                .and_then(|v| v.parse::<uuid::Uuid>().ok()),
        )
        .bind(key)
        .bind(
            item.get("created_at")
                .or_else(|| item.get("emitted_at"))
                .or_else(|| item.get("noticed_at"))
                .and_then(|v| v.as_str())
                .and_then(|v| v.parse::<chrono::DateTime<chrono::Utc>>().ok()),
        )
        .bind(reason)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま
    fn st64_rejected_content_hash_is_stable() {
        assert_eq!(content_hash("{}"), content_hash("{}"));
        assert_ne!(content_hash("{}"), content_hash("{\"x\":1}"));
    }
}
