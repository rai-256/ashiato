// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { jstMoment } from "./archives";
import {
  daysLeftLabel,
  gbLabel,
  levelLabel,
  missingReasonLabel,
  sourceLabel,
  STORAGE_DOC,
  tooLargeLine,
  type MediaStorage,
  type StorageDrive,
  type StorageSource,
} from "./mediaStorage";
import { msg } from "./messages";
import { useScheme } from "./scheme";
import { font, SCHEMES, tone, TYPE } from "./tokens";

const m = msg("mediaStorage");

function DriveBlock({ drive, guide }: { drive: StorageDrive; guide: number }): React.ReactElement {
  const roles = drive.roles.map((r) => m.role[r] ?? r).join(m.roleSeparator);
  return (
    <div data-testid={`storage-drive-${drive.name}`}>
      <p style={{ margin: 0 }}>{m.drive(drive.name, roles, gbLabel(drive.free_bytes), gbLabel(drive.total_bytes))}</p>
      {drive.lines.map((l) => (
        <p key={l.kind} data-testid={`storage-line-${drive.name}-${l.kind}`} style={{ margin: 0 }}>
          {m.lineText(m.line[l.kind] ?? l.kind, gbLabel(l.bytes), daysLeftLabel(l.days_left, drive.estimated))}
        </p>
      ))}
      <p style={{ margin: 0 }}>{m.growth(gbLabel(drive.yearly_bytes), gbLabel(guide))}</p>
      {drive.estimated && (
        <p data-testid={`storage-estimated-${drive.name}`} style={{ margin: 0 }}>
          {m.estimatedNote}
        </p>
      )}
    </div>
  );
}

function SourceBlock({ s }: { s: StorageSource }): React.ReactElement {
  const name = sourceLabel(s.logical_source);
  return (
    <div data-testid={`storage-source-${s.logical_source}`}>
      <p style={{ margin: 0 }}>
        {s.originals_stored === null
          ? m.sourceNoOriginal(name, s.records)
          : m.source(name, s.records, m.stored(s.originals_stored.count, gbLabel(s.originals_stored.bytes)), s.originals_waiting ?? 0)}
      </p>
      {s.missing.length > 0 && (
        <p data-testid={`storage-missing-${s.logical_source}`} style={{ margin: 0 }}>
          {m.missingHeading}: {s.missing.map((x) => m.missingItem(missingReasonLabel(x.reason), x.count)).join(" / ")}
        </p>
      )}
    </div>
  );
}

/** 稼働状況の「原本の置き場」の欄（CH30 / design D10（仮））。格子と別々に読み込む。 */
export function MediaStoragePanel({
  status,
  failed = false,
}: {
  status: MediaStorage | null;
  failed?: boolean;
}): React.ReactElement {
  const c = SCHEMES[useScheme()];
  return (
    <section
      data-testid="media-storage"
      style={{
        font: font(TYPE.body, 400, 1.6),
        color: tone(c.text),
        borderStyle: "solid",
        borderWidth: 1,
        borderColor: tone(c.muted),
        padding: 8,
        marginBottom: 12,
      }}
    >
      <strong style={{ display: "block" }}>{m.title}</strong>
      {failed && <p data-testid="media-storage-failed" style={{ margin: 0 }}>{m.failed}</p>}
      {!failed && status === null && <p data-testid="media-storage-loading" style={{ margin: 0 }}>{m.loading}</p>}
      {status !== null && (
        <>
          <p data-testid="storage-level" style={{ margin: 0 }}>{levelLabel(status.level)}</p>
          {status.level !== "ok" && (
            <p data-testid="storage-procedure" style={{ margin: 0 }}>{m.procedure(STORAGE_DOC)}</p>
          )}
          {status.refusing !== null && (
            <p data-testid="storage-refusing" style={{ margin: 0 }}>
              {m.refusing(jstMoment(status.refusing.since), status.refusing.count)}
            </p>
          )}
          {status.drives.length === 0 && <p style={{ margin: 0 }}>{m.noDrives}</p>}
          {status.drives.map((d) => (
            <DriveBlock key={d.name} drive={d} guide={status.yearly_guide_bytes} />
          ))}
          <strong style={{ display: "block" }}>{m.sourcesHeading}</strong>
          {status.sources.map((s) => (
            <SourceBlock key={s.logical_source} s={s} />
          ))}
          <div data-testid="storage-too-large">
            <p style={{ margin: 0 }}>
              {status.too_large_videos.count === 0 ? m.tooLargeNone : m.tooLargeHeading(status.too_large_videos.count)}
            </p>
            {status.too_large_videos.items.map((v, i) => (
              <p key={i} data-testid="storage-too-large-item" style={{ margin: 0 }}>
                {tooLargeLine(v)}
              </p>
            ))}
          </div>
        </>
      )}
    </section>
  );
}
