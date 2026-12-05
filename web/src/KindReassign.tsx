// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useState } from "react";
import { reassignKind, type Kind } from "./kinds";
import { msg } from "./messages";
import { reasonOf, type Outcome } from "./satellites";
import { FOCUS_ATTR } from "./scheme";
import { destructiveStyle, inputStyle, primaryStyle, sectionStyle } from "./surface";
import { DESTRUCTIVE_TARGET_PX, font, SPACE, TYPE, type SchemeColors } from "./tokens";

const m = msg("satellites").reassign;
const ring = { [FOCUS_ATTR]: "" };
const wrap = { wordBreak: "break-all", overflowWrap: "anywhere" } as const;
const UNCLASSIFIED = "unclassified";

interface Props {
  registry: Kind[] | null;
  /** 登録簿を読めなかった（読み込み中は false）。 */
  failed: boolean;
  colors: SchemeColors;
  /** 選び直しが通った後に、種類の登録簿を読み直す。 */
  onReassigned: () => Promise<void>;
}

/**
 * 設定画面の「衛星と資格情報」の節の後の、マイアクティビティの製品の種類を選び直す欄（ST38 / design D9・D19）。
 * `unclassified` へはパスワードなし、ほかへは承認と同じ確認（パスワード）を開く。
 */
export function KindReassign({ registry, failed, colors: c, onReassigned }: Props): React.ReactElement {
  const [ask, setAsk] = useState<{ source: string; kind: string } | null>(null);
  const [password, setPassword] = useState("");
  const [reason, setReason] = useState<string | null>(null);
  const [working, setWorking] = useState(false);

  if (registry === null && !failed) return <></>;

  const choices = (registry ?? []).filter((k) => !k.field_only);
  const products = (registry ?? [])
    .flatMap((k) => k.sources.filter((s) => s.reassignable).map((s) => ({ source: s, current: k })))
    .sort((a, b) => a.source.display_name.localeCompare(b.source.display_name, "ja"));
  const nameOf = (kind: string): string => choices.find((k) => k.name === kind)?.display_name ?? kind;

  const closeAsk = (): void => {
    setAsk(null);
    setPassword("");
    setReason(null);
  };

  const send = async (source: string, kind: string, pw: string | null): Promise<boolean> => {
    setWorking(true);
    const out: Outcome<undefined> = await reassignKind(source, kind, pw);
    setWorking(false);
    if (out.at !== "ok") {
      setReason(reasonOf(out, "other"));
      return false;
    }
    await onReassigned();
    return true;
  };

  const choose = async (source: string, kind: string): Promise<void> => {
    setPassword("");
    setReason(null);
    if (kind === UNCLASSIFIED) {
      setAsk(null);
      await send(source, kind, null);
      return;
    }
    setAsk({ source, kind });
  };

  return (
    <section data-testid="reassign-section" aria-labelledby="reassign-title" style={sectionStyle(c, c.surface1)}>
      <h2 id="reassign-title" style={{ font: font(TYPE.body, 600), margin: "0 0 6px" }}>
        {m.title}
      </h2>
      <p style={{ margin: "0 0 8px", ...wrap }}>{m.lead}</p>
      {registry === null && <p role="alert">{m.loadFailed}</p>}
      {registry !== null && products.length === 0 && <p>{m.none}</p>}
      {products.map(({ source, current }) => {
        const asking = ask?.source === source.logical_source ? ask : null;
        return (
          <div key={source.logical_source} data-testid="reassign-product" data-source={source.logical_source} style={{ margin: "0 0 8px", minWidth: 0 }}>
            <label style={{ display: "grid", gap: 2, minWidth: 0, ...wrap }}>
              {source.display_name}
              <select
                aria-label={m.choose(source.display_name)}
                value={current.name}
                disabled={working}
                {...ring}
                style={{ ...inputStyle(c), minHeight: DESTRUCTIVE_TARGET_PX, maxWidth: "100%" }}
                onChange={(e) => void choose(source.logical_source, e.target.value)}
              >
                {choices.map((k) => (
                  <option key={k.name} value={k.name}>
                    {k.display_name}
                  </option>
                ))}
              </select>
            </label>
            {asking !== null && (
              <form
                data-testid="reassign-confirm"
                aria-label={m.confirmHeading(source.display_name, nameOf(asking.kind))}
                style={{ display: "grid", gap: 6, marginTop: 6 }}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (working) return;
                  void send(asking.source, asking.kind, password).then((ok) => {
                    if (ok) closeAsk();
                  });
                }}
              >
                <p style={{ margin: 0, font: font(TYPE.body, 600), ...wrap }}>{m.confirmHeading(source.display_name, nameOf(asking.kind))}</p>
                <label style={{ display: "grid", gap: 2, minWidth: 0 }}>
                  {msg("satellites").approvals.password}
                  <input
                    type="password"
                    autoFocus
                    autoComplete="off"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    {...ring}
                    style={{ ...inputStyle(c), minHeight: DESTRUCTIVE_TARGET_PX, minWidth: 0 }}
                  />
                </label>
                {reason !== null && (
                  <p role="alert" data-testid="reassign-reason" style={{ margin: 0, font: font(TYPE.caption), ...wrap }}>
                    {reason}
                  </p>
                )}
                <div style={{ display: "flex", flexWrap: "wrap", gap: SPACE.targetGap }}>
                  <button
                    type="submit"
                    disabled={working}
                    {...ring}
                    style={{ ...primaryStyle(c), minHeight: DESTRUCTIVE_TARGET_PX, minWidth: DESTRUCTIVE_TARGET_PX, padding: "8px 14px" }}
                  >
                    {m.go}
                  </button>
                  <button type="button" {...ring} style={destructiveStyle(c)} onClick={closeAsk}>
                    {msg("common").cancel}
                  </button>
                </div>
              </form>
            )}
          </div>
        );
      })}
      {ask === null && reason !== null && (
        <p role="alert" data-testid="reassign-reason" style={{ margin: 0, font: font(TYPE.caption), ...wrap }}>
          {reason}
        </p>
      )}
    </section>
  );
}
