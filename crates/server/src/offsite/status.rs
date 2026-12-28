use chrono::{DateTime, SubsecRound as _, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use super::restic::ResticFailure;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OffsiteFailureKind {
    NotConfigured,
    NotPrivateNetwork,
    Unreachable,
    AuthFailed,
    RepoMismatch,
    RepoMissing,
    NoSpace,
    SendFailed,
    SourceUnreadable,
    VerifyFailed,
    PruneFailed,
}

impl OffsiteFailureKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::NotPrivateNetwork => "not_private_network",
            Self::Unreachable => "unreachable",
            Self::AuthFailed => "auth_failed",
            Self::RepoMismatch => "repo_mismatch",
            Self::RepoMissing => "repo_missing",
            Self::NoSpace => "no_space",
            Self::SendFailed => "send_failed",
            Self::SourceUnreadable => "source_unreadable",
            Self::VerifyFailed => "verify_failed",
            Self::PruneFailed => "prune_failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OffsiteFailure {
    pub at: DateTime<Utc>,
    pub kind: OffsiteFailureKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OffsiteSent {
    pub name: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OffsiteSending {
    pub name: String,
    pub completed_parts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OffsitePruneSkipped {
    pub at: DateTime<Utc>,
    pub reason: String,
}

/// 写しを置いた保管庫。URL と、保管庫が作られたときに restic が乱数で付けた id で見分ける。
/// 鍵を替えると必ず新しい保管庫になる（`offsite-key new --replace`）ので、鍵から作った値を持たなくても替わった事が分かる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyTarget {
    pub url: String,
    pub id: String,
}

impl CopyTarget {
    pub fn new(url: &str, id: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_owned(),
            id: id.to_owned(),
        }
    }

    pub fn has_url(&self, url: &str) -> bool {
        self.url == url.trim_end_matches('/')
    }
}

/// 最後に送れた写しの保管庫。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentTarget {
    #[serde(flatten)]
    pub copy: CopyTarget,
    /// ほかの保管庫から替えて、ここへ初めて送れた時刻。最初の保管庫なら空。
    #[serde(default)]
    pub replaced_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OffsiteStatusRecord {
    pub status: String,
    pub last_sent: Option<OffsiteSent>,
    /// `last_sent` を送った保管庫。これを持たない版が書いた記録では空（`trial::adopt` が起動のときに埋める）。
    pub sent_target: Option<SentTarget>,
    pub sending: Option<OffsiteSending>,
    pub last_failure: Option<OffsiteFailure>,
    pub snapshots: u64,
    pub repository_bytes: u64,
    pub prune_skipped: Option<OffsitePruneSkipped>,
    pub last_retention_only: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_retention_deleted: u64,
    #[serde(default)]
    pub last_retention_reason: Option<String>,
    pub key_fingerprint: Option<String>,
    pub local_encryption: bool,
}

impl OffsiteStatusRecord {
    /// 送れた事を残す。前に送れた保管庫と違えば、替わった時刻も残す。
    pub fn record_sent(&mut self, sent: OffsiteSent, copy: CopyTarget) {
        if self.sent_target.as_ref().map(|target| &target.copy) != Some(&copy) {
            // 知らせの台帳（DB）の時刻はマイクロ秒までなので、比べて揃うように粗くしておく
            let replaced_at = self
                .last_sent
                .is_some()
                .then(|| sent.finished_at.trunc_subsecs(3));
            self.sent_target = Some(SentTarget { copy, replaced_at });
        }
        self.last_sent = Some(sent);
    }

    pub fn monthly_cost_yen(&self, yen_per_gb_month: u64) -> u64 {
        let gib = self.repository_bytes.saturating_add((1 << 30) - 1) / (1 << 30);
        gib.saturating_mul(yen_per_gb_month)
    }

    pub fn cost_over_limit(&self, yen_per_gb_month: u64) -> bool {
        self.monthly_cost_yen(yen_per_gb_month) > 100
    }
}

pub fn failure_kind(error: &anyhow::Error) -> OffsiteFailureKind {
    match error.to_string().as_str() {
        "not_private_network" => return OffsiteFailureKind::NotPrivateNetwork,
        "repo_mismatch" => return OffsiteFailureKind::RepoMismatch,
        "repo_missing" => return OffsiteFailureKind::RepoMissing,
        _ => {}
    }
    error
        .downcast_ref::<super::restic::ResticError>()
        .map(|error| match error.0 {
            ResticFailure::Unreachable => OffsiteFailureKind::Unreachable,
            ResticFailure::AuthFailed => OffsiteFailureKind::AuthFailed,
            ResticFailure::RepoMismatch => OffsiteFailureKind::RepoMismatch,
            ResticFailure::RepoMissing => OffsiteFailureKind::RepoMissing,
            ResticFailure::NoSpace => OffsiteFailureKind::NoSpace,
            ResticFailure::SendFailed => OffsiteFailureKind::SendFailed,
            ResticFailure::SourceUnreadable => OffsiteFailureKind::SourceUnreadable,
            ResticFailure::VerifyFailed => OffsiteFailureKind::VerifyFailed,
            ResticFailure::PruneFailed => OffsiteFailureKind::PruneFailed,
        })
        .unwrap_or(OffsiteFailureKind::SendFailed)
}

/// 起動のときに送り手を作れなかった（前の回の一時の写しを消せない など）ことを状態の口に残す（review R80）。
/// 呼び手は保管先と鍵がそろっているときだけ呼ぶ（そろっていなければ送るものが無い）。
pub fn record_start_failure(state_dir: &Path, at: DateTime<Utc>) {
    let mut record = read(state_dir);
    record.status = "failing".to_owned();
    record.sending = None;
    record.last_failure = Some(OffsiteFailure {
        at,
        kind: OffsiteFailureKind::SendFailed,
    });
    let _ = write(state_dir, &record);
}

/// 保持だけの回の接続失敗を、次の回へ残す。
pub fn record_retention_failure(state_dir: &Path, at: DateTime<Utc>, error: &anyhow::Error) {
    let mut record = read(state_dir);
    record.last_failure = Some(OffsiteFailure {
        at,
        kind: failure_kind(error),
    });
    let _ = write(state_dir, &record);
}

/// 今すぐの送りを始められなかった、または送りに失敗したことを残す。
pub fn record_send_failure(state_dir: &Path, at: DateTime<Utc>, error: &anyhow::Error) {
    let mut record = read(state_dir);
    record.status = "failing".to_owned();
    record.sending = None;
    record.last_failure = Some(OffsiteFailure {
        at,
        kind: failure_kind(error),
    });
    let _ = write(state_dir, &record);
}

pub fn read(state_dir: &Path) -> OffsiteStatusRecord {
    fs::read(state_dir.join("offsite/status.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn read_fingerprint(state_dir: &Path) -> Option<String> {
    fs::read(state_dir.join("offsite/key.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.get("fingerprint")?.as_str().map(str::to_owned))
}

pub fn write(state_dir: &Path, record: &OffsiteStatusRecord) -> std::io::Result<()> {
    let directory = state_dir.join("offsite");
    fs::create_dir_all(&directory)?;
    let path = directory.join("status.json");
    let temporary = path.with_extension("tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(record).map_err(std::io::Error::other)?,
    )?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn st31_status_record_round_trips_only_closed_fields() {
        let now = Utc::now();
        let record = OffsiteStatusRecord {
            status: "failing".to_owned(),
            last_sent: Some(OffsiteSent {
                name: "20261212T000000Z-full".to_owned(),
                started_at: now,
                finished_at: now,
            }),
            sending: Some(OffsiteSending {
                name: "20261213T000000Z-full".to_owned(),
                completed_parts: 2,
            }),
            last_failure: Some(OffsiteFailure {
                at: now,
                kind: OffsiteFailureKind::AuthFailed,
            }),
            snapshots: 1,
            repository_bytes: 40 * (1 << 30),
            key_fingerprint: Some("01234567".to_owned()),
            local_encryption: true,
            ..OffsiteStatusRecord::default()
        };
        let json = serde_json::to_string(&record).unwrap();
        assert!(!json.contains("password"));
        assert!(!json.contains("path"));
        assert_eq!(
            serde_json::from_str::<OffsiteStatusRecord>(&json).unwrap(),
            record
        );
        assert_eq!(record.monthly_cost_yen(3), 120);
        assert!(record.cost_over_limit(3));
    }
}
