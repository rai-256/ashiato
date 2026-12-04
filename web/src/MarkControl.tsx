// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useState } from "react";
import { msg } from "./messages";
import { FOCUS_ATTR } from "./scheme";
import { controlStyle as control } from "./surface";
import { SCHEMES, SPACE, type Scheme } from "./tokens";
import { release as releaseMark, withhold as withholdMark } from "./withhold";

const m = msg("day");
const common = msg("common");

/**
 * 「衛星に出さない」の付け外し 1 つ分の状態（ST24 / D15・D25（仮））。付けるときは確認なし、外すときだけその場で確認する。
 * 応答が返るまで押せず、失敗なら印は元のまま失敗をその場に出す。滞在・その日の気分・滞在の気分が使う。
 * `onChange` には応答の件数も渡す（外して件数 0 なら、印が残っていることがある。呼ぶ側が読み直す。code.md R6）。
 */
export function useMarkControl(id: string, withheld: boolean, onChange: (now: boolean, count: number) => void): MarkControlState {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  const run = (call: typeof withholdMark, now: boolean): void => {
    if (busy) return;
    setBusy(true);
    setFailed(false);
    void call(id).then((res) => {
      setBusy(false);
      if (res.ok) {
        setConfirming(false);
        onChange(now, res.count);
      } else {
        setFailed(true);
      }
    });
  };

  return {
    confirming,
    busy,
    failed,
    press: (): void => {
      if (busy) return;
      if (withheld) setConfirming(true);
      else run(withholdMark, true);
    },
    // 確認を閉じるときは前の失敗の文言も消す（閉じた後に失敗だけが残らない。code.md R23）
    cancel: (): void => {
      if (busy) return;
      setConfirming(false);
      setFailed(false);
    },
    release: (): void => run(releaseMark, false),
  };
}

export interface MarkControlState {
  confirming: boolean;
  busy: boolean;
  failed: boolean;
  press: () => void;
  cancel: () => void;
  release: () => void;
}

/** 付け外しのボタン。`compact` は 24 px の欄（気分の欄）に収める形。 */
export function MarkButton({ state, withheld, scheme, prefix = "withhold", compact = false }: { state: MarkControlState; withheld: boolean; scheme: Scheme; prefix?: string; compact?: boolean }): React.ReactElement {
  const c = SCHEMES[scheme];
  return (
    <button
      type="button"
      data-testid={`${prefix}-button`}
      aria-disabled={state.busy}
      {...{ [FOCUS_ATTR]: "" }}
      onClick={state.press}
      style={compact ? { ...control(c), flex: "none", height: 24, padding: "0 8px", lineHeight: "20px", whiteSpace: "nowrap" } : control(c)}
    >
      {withheld ? m.withholdRelease : m.withhold}
    </button>
  );
}

/** 外すときの確認（その場に出す。外した後に何が起きるかは書かない）。 */
export function MarkConfirm({ state, text, scheme, prefix = "withhold" }: { state: MarkControlState; text: string; scheme: Scheme; prefix?: string }): React.ReactElement {
  const c = SCHEMES[scheme];
  return (
    <div data-testid={`${prefix}-release-confirm`}>
      <p style={{ margin: 0 }}>{text}</p>
      <button type="button" aria-disabled={state.busy} {...{ [FOCUS_ATTR]: "" }} onClick={state.cancel} style={control(c)}>
        {common.cancel}
      </button>
      <button type="button" aria-disabled={state.busy} {...{ [FOCUS_ATTR]: "" }} onClick={state.release} style={{ ...control(c), marginLeft: SPACE.targetGap }}>
        {m.withholdReleaseYes}
      </button>
    </div>
  );
}

export function MarkFailed({ prefix = "withhold" }: { prefix?: string }): React.ReactElement {
  return (
    <p role="alert" data-testid={`${prefix}-failed`} style={{ margin: "4px 0 0" }}>
      {m.withholdFailed}
    </p>
  );
}

/** 滞在の詳細・滞在の気分の置き場に使う、ボタンと確認と失敗の一式。 */
export function MarkControl({ id, withheld, onChange, confirmText, scheme, prefix = "withhold" }: { id: string; withheld: boolean; onChange: (now: boolean, count: number) => void; confirmText: string; scheme: Scheme; prefix?: string }): React.ReactElement {
  const state = useMarkControl(id, withheld, onChange);
  return (
    <div data-testid={`${prefix}-control`} style={{ marginTop: 8 }}>
      {state.confirming ? <MarkConfirm state={state} text={confirmText} scheme={scheme} prefix={prefix} /> : <MarkButton state={state} withheld={withheld} scheme={scheme} prefix={prefix} />}
      {state.failed && <MarkFailed prefix={prefix} />}
    </div>
  );
}
