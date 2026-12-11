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
