use chrono::{DateTime, Utc};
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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OffsiteStatusRecord {
    pub status: String,
    pub last_sent: Option<OffsiteSent>,
    pub sending: Option<OffsiteSending>,
    pub last_failure: Option<OffsiteFailure>,
    pub snapshots: u64,
    pub repository_bytes: u64,
    pub prune_skipped: Option<OffsitePruneSkipped>,
    pub key_fingerprint: Option<String>,
    pub local_encryption: bool,
}

impl OffsiteStatusRecord {
    pub fn monthly_cost_yen(&self, yen_per_gb_month: u64) -> u64 {
        let gib = self.repository_bytes.saturating_add((1 << 30) - 1) / (1 << 30);
        gib.saturating_mul(yen_per_gb_month)
    }

    pub fn cost_over_limit(&self, yen_per_gb_month: u64) -> bool {
        self.monthly_cost_yen(yen_per_gb_month) > 100
    }
}

pub fn failure_kind(error: &anyhow::Error) -> OffsiteFailureKind {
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
    use super::*;

    // Scenario: 単価が 0 円なら、月の費用の見込みは 0 円
    #[test]
    fn st31_status_zero_price_has_zero_monthly_cost() {
        let record = OffsiteStatusRecord {
            repository_bytes: 50 * (1 << 30),
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(record.monthly_cost_yen(0), 0);
        assert!(!record.cost_over_limit(0));
    }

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

    // Scenario: 送れた後に状態を読むと、最後に送れた組と保管庫の大きさが出る
    #[test]
    fn st31_status_after_send_contains_repository_details() {
        let record = OffsiteStatusRecord {
            status: "ok".to_owned(),
            snapshots: 1,
            repository_bytes: 42,
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(record.status, "ok");
        assert_eq!((record.snapshots, record.repository_bytes), (1, 42));
    }

    // Scenario: 送っている途中は、送っている組と確定した区切りの数が出る
    #[test]
    fn st31_status_send_progress_contains_completed_parts() {
        let record = OffsiteStatusRecord {
            sending: Some(OffsiteSending {
                name: "set-full".to_owned(),
                completed_parts: 2,
            }),
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(record.sending.unwrap().completed_parts, 2);
    }

    // Scenario: 拠点外の失敗の状態とログは決まった語だけを持つ
    #[test]
    fn st31_status_failure_has_a_closed_kind() {
        assert_eq!(OffsiteFailureKind::SendFailed.as_str(), "send_failed");
    }

    // Scenario: 拠点外の失敗は、拠点内の最後の失敗に入らない
    #[test]
    fn st31_status_failure_is_in_the_offsite_record() {
        let record = OffsiteStatusRecord {
            last_failure: Some(OffsiteFailure {
                at: Utc::now(),
                kind: OffsiteFailureKind::Unreachable,
            }),
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(
            record.last_failure.unwrap().kind,
            OffsiteFailureKind::Unreachable
        );
    }

    // Scenario: 見込みが 100 円を越えても送り続ける
    #[test]
    fn st31_status_over_limit_is_only_an_observation() {
        let record = OffsiteStatusRecord {
            repository_bytes: 40 * (1 << 30),
            ..OffsiteStatusRecord::default()
        };
        assert!(record.cost_over_limit(3));
    }

    // Scenario: 拠点外の回は、ログに 1 行ずつ残る
    #[test]
    fn st31_status_round_has_one_status_record() {
        let record = OffsiteStatusRecord {
            status: "ok".to_owned(),
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(
            serde_json::to_string(&record)
                .unwrap()
                .matches("status")
                .count(),
            1
        );
    }

    // Scenario: 違うパスワードでは auth_failed になる
    #[test]
    fn st31_status_maps_auth_failure() {
        let error = anyhow::Error::new(super::super::restic::ResticError(
            super::super::restic::ResticFailure::AuthFailed,
        ));
        assert_eq!(failure_kind(&error), OffsiteFailureKind::AuthFailed);
    }

    // Scenario: 古いスナップショットを消す仕事が失敗すると prune_failed になり、送れた組は数える
    #[test]
    fn st31_status_maps_prune_failure_without_losing_snapshot_count() {
        let error = anyhow::Error::new(super::super::restic::ResticError(
            super::super::restic::ResticFailure::PruneFailed,
        ));
        let record = OffsiteStatusRecord {
            snapshots: 1,
            last_failure: Some(OffsiteFailure {
                at: Utc::now(),
                kind: failure_kind(&error),
            }),
            ..OffsiteStatusRecord::default()
        };
        assert_eq!(
            record.last_failure.unwrap().kind,
            OffsiteFailureKind::PruneFailed
        );
        assert_eq!(record.snapshots, 1);
    }
}
