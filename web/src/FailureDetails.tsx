// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { msg } from "./messages";

const m = msg("common");

/** 利用者向けの失敗文と、開いたときだけ見える内部の原因を分ける。 */
export function FailureDetails({ message, why }: { message: string; why: string }): React.ReactElement {
  return (
    <div>
      <span role="alert">{message}</span>{" "}
      <details>
        <summary>{m.details}</summary>
        <code>{why}</code>
      </details>
    </div>
  );
}

/**
 * 断られた知らない種別の名前を、文の外の「詳しく」に置く（CH31 R32。browsing-views「画面に作り手の言葉を出さない」(3)）。
 * `why` が `null` のとき（種別ごとの文がある・届かなかった）は何も出さない。
 */
export function WhyDetails({ why }: { why: string | null }): React.ReactElement | null {
  if (why === null) return null;
  return (
    <details data-testid="why-details">
      <summary>{m.details}</summary>
      <code>{why}</code>
    </details>
  );
}
