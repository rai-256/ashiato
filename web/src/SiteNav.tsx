// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect } from "react";
import { msg } from "./messages";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { linkStyle } from "./surface";
import { font, SCHEMES, TYPE } from "./tokens";
import "./site-nav.css";
import { useLeave } from "./leave";
import { dayFromHash } from "./stays";

type Destination = "day" | "coverage" | "master" | "settings";

const destinations: { key: Destination; href: string }[] = [
  { key: "day", href: "#/day/" },
  { key: "coverage", href: "#/coverage" },
  { key: "master", href: "#/master" },
  { key: "settings", href: "#/settings" },
];

export function currentDestination(hash: string, today: string): Destination | undefined {
  // 1 日の画面は Root と同じ読み方（`dayFromHash`）で決める。Root が今日の 1 日を出すアドレスなら「1 日」を今いる画面にする
  // （`#/day/abc`・末尾の `/` 付きの今日の日付など。review/code.md R35）
  const day = dayFromHash(hash);
  if (day !== undefined) return day === null || day === today ? "day" : undefined;
  if (hash === "#/" || hash === "") return "day";
  if (/^#\/coverage\/?$/.test(hash)) return "coverage";
  if (/^#\/master(?:\/places)?\/?$/.test(hash)) return "master";
  if (/^#\/settings(?:\/(?:satellites|pause))?\/?$/.test(hash)) return "settings";
  if (/^#\/feel(?:\/.*)?$/.test(hash)) return undefined;
  return "day";
}

export function SiteNav({ hash, today }: { hash: string; today: string }): React.ReactElement {
  const scheme = useScheme();
  const c = SCHEMES[scheme];
  const m = msg("nav");
  const current = currentDestination(hash, today);
  const { requestLeave } = useLeave();

  useEffect(() => {
    document.body.classList.add("site-nav-visible");
    return () => document.body.classList.remove("site-nav-visible");
  }, []);

  return (
    <nav className="site-nav" aria-label={m.label} style={{ background: `hsl(${c.ground[0]} ${c.ground[1]}% ${c.ground[2]}%)`, color: `hsl(${c.text[0]} ${c.text[1]}% ${c.text[2]}%)` }}>
      {destinations.map(({ key, href }) =>
        current === key ? (
          <span
            key={key}
            aria-current="page"
            className="site-nav-link"
            style={{ ...linkStyle(c), font: font(TYPE.caption, 600) }}
          >
            {m[key]}
          </span>
        ) : (
          <a key={key} href={href} data-testid={`to-${key}`} className="site-nav-link" {...{ [FOCUS_ATTR]: "" }} style={linkStyle(c)} onClick={(event) => {
            if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button !== 0) return;
            event.preventDefault();
            requestLeave(() => { window.location.hash = href; });
          }}>
            {m[key]}
          </a>
        ),
      )}
    </nav>
  );
}
