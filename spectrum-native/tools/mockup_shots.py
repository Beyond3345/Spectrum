#!/usr/bin/env python3
"""Render each "Blueprint N" mockup in docs/gpui-rewrite-plan.html to PNGs, light and dark, so a UI
session can put its own snapshots beside the plan's design and audit them.

    python3 spectrum-native/tools/mockup_shots.py            # every blueprint
    python3 spectrum-native/tools/mockup_shots.py 6 6B 13A   # just these

Writes spectrum-native/target/mockups/blueprint-<id>-{light,dark}.png using headless Google Chrome
and the plan's own CSS (so colours and spacing are exactly the plan's).
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "docs" / "gpui-rewrite-plan.html"
OUT = ROOT / "spectrum-native" / "target" / "mockups"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
HEADING = re.compile(r"<h([34])[^>]*>\s*Blueprint (\d+[A-Z]?)\b")


def sections(html: str):
    """`(id, markup)` for every Blueprint heading, up to the next heading of the same or higher level."""
    found = list(HEADING.finditer(html))
    for i, m in enumerate(found):
        level = int(m.group(1))
        end_re = re.compile(rf"<h[2-{level}][\s>]")
        nxt = end_re.search(html, m.end())
        end = nxt.start() if nxt else len(html)
        yield m.group(2), html[m.start():end]


def main() -> int:
    html = PLAN.read_text(encoding="utf-8")
    head = re.search(r"(?s)<head>(.*?)</head>", html).group(1)
    wanted = {a.upper() for a in sys.argv[1:]}
    OUT.mkdir(parents=True, exist_ok=True)
    done = []
    with tempfile.TemporaryDirectory() as tmp:
        for bid, markup in sections(html):
            if wanted and bid.upper() not in wanted:
                continue
            for theme in ("light", "dark"):
                page = Path(tmp) / f"bp-{bid}-{theme}.html"
                page.write_text(
                    f'<!doctype html><html data-theme="{theme}"><head>{head}'
                    "<style>body{margin:0;padding:24px;background:var(--bg-canvas)}"
                    ".standalone{max-width:1100px}</style></head>"
                    f'<body><div class="standalone">{markup}</div></body></html>',
                    encoding="utf-8",
                )
                png = OUT / f"blueprint-{bid}-{theme}.png"
                subprocess.run(
                    [CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                     f"--screenshot={png}", "--window-size=1160,1500",
                     "--default-background-color=00000000", page.as_uri()],
                    check=True, capture_output=True, timeout=60,
                )
                done.append(png.name)
    print(f"{len(done)} images in {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
