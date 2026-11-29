#!/usr/bin/env python3
"""Show build progress in docs/gpui-rewrite-plan.html.

    python3 spectrum-native/tools/tick_plan.py --sessions 0a 0b ... --dod p0-2 p1-1 ...

- Writes a session tracker (one checkbox per session in docs/REWRITE_V3_PLAN.md's table, ticked when
  merged) at the top of the plan's phases section, between marker comments, so re-running replaces it.
- Ticks the given phase "Definition of Done" boxes by their data-id. Ticks are `checked`
  attributes, which the page's own script keeps (it only ever adds ticks from browser storage).

Both kinds of box feed the page's Rebuild Checklist counter. Run split_blueprint.py afterwards.
"""
import argparse
import html
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "docs" / "gpui-rewrite-plan.html"
TABLE = ROOT / "docs" / "REWRITE_V3_PLAN.md"
START, END = "<!-- session-tracker:start -->", "<!-- session-tracker:end -->"


def sessions():
    rows = []
    for line in TABLE.read_text(encoding="utf-8").splitlines():
        m = re.match(r"^\| (\d+[a-z]?) \| ([^|]+)\|", line)
        if m:
            rows.append((m.group(1), m.group(2).strip()))
    # phase order, then letter (1f sits with phase 1)
    key = lambda r: (int(re.match(r"\d+", r[0]).group()), r[0])
    return sorted(rows, key=key)


def tracker(done):
    rows = sessions()
    ticked = sum(1 for sid, _ in rows if sid in done)
    items = "\n".join(
        f'          <label class="phase-check"><input type="checkbox" data-id="s-{sid}"'
        f'{" checked" if sid in done else ""}><span><code>{sid}</code> {html.escape(title)}</span></label>'
        for sid, title in rows
    )
    return f"""{START}
        <div class="phase-dod" style="margin:14px 0 22px">
          <strong>Build sessions: {ticked} of {len(rows)} merged</strong> (ticked by the build as each session lands; the
          phase checkboxes below tick when a phase's Definition of Done is fully met on macOS and Windows)
{items}
        </div>
        {END}"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sessions", nargs="*", default=[])
    ap.add_argument("--dod", nargs="*", default=[])
    a = ap.parse_args()
    s = PLAN.read_text(encoding="utf-8")
    block = tracker(set(a.sessions))
    if START in s:
        s = re.sub(re.escape(START) + r".*?" + re.escape(END), lambda _: block, s, flags=re.S)
    else:
        # right after the phases section's intro paragraph
        m = re.search(r'<section id="phases"[^>]*>.*?</p>', s, flags=re.S)
        s = s[: m.end()] + "\n        " + block + s[m.end():]
    for did in a.dod:
        s, n = re.subn(rf'(<input type="checkbox" data-id="{re.escape(did)}")(?! checked)', r"\1 checked", s)
        if n == 0 and f'data-id="{did}" checked' not in s:
            raise SystemExit(f"no checkbox {did}")
    PLAN.write_text(s, encoding="utf-8")
    print(f"tracker: {len(a.sessions)} sessions ticked; phase boxes ticked: {', '.join(a.dod) or 'none'}")


if __name__ == "__main__":
    main()
