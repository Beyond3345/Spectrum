#!/usr/bin/env python3
"""Split docs/gpui-rewrite-plan.html into small Markdown files in docs/blueprint/.

The HTML stays the source (the user edits it); sessions read only the sections they need instead of
the whole ~120k-token page. Run after every blueprint edit:

    python3 spectrum-native/tools/split_blueprint.py

Splits at each top-level section, each "Blueprint N" mockup, each "PHASE N" and each landmine
section; drops <style>, <script> and embedded images; keeps <pre> blocks as fenced code.
"""
import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "docs" / "gpui-rewrite-plan.html"
OUT = ROOT / "docs" / "blueprint"


def to_markdown(src: str) -> str:
    s = re.sub(r"(?s)<(script|style)[^>]*>.*?</\1>", "", src)
    s = re.sub(r"(?s)<!--.*?-->", "", s)
    s = re.sub(r'<img[^>]*>', "", s)
    # keep code blocks verbatim (as text), fenced
    blocks = []

    def keep(m):
        code = html.unescape(re.sub(r"<[^>]+>", "", m.group(1)))
        blocks.append(code.strip("\n"))
        return f"\n@@CODE{len(blocks) - 1}@@\n"

    s = re.sub(r"(?s)<pre[^>]*>(.*?)</pre>", keep, s)
    s = re.sub(r"<h([1-4])[^>]*>", lambda m: "\n\n" + "#" * int(m.group(1)) + " ", s)
    s = re.sub(r"</h[1-4]>", "\n", s)
    s = re.sub(r"<li[^>]*>", "\n- ", s)
    s = re.sub(r"<(br|/p|/li|/tr|/div|/ul|/ol|/table)[^>]*>", "\n", s)
    s = re.sub(r"</t[dh]>", " | ", s)
    s = re.sub(r"<(strong|b)>", "**", s)
    s = re.sub(r"</(strong|b)>", "**", s)
    s = re.sub(r"<code[^>]*>", "`", s)
    s = s.replace("</code>", "`")
    s = re.sub(r"<[^>]+>", "", s)
    s = html.unescape(s)
    lines = [l.strip() for l in s.splitlines()]
    s = "\n".join(l for l in lines)
    s = re.sub(r"\n{3,}", "\n\n", s)
    for i, code in enumerate(blocks):
        s = s.replace(f"@@CODE{i}@@", f"```\n{code}\n```")
    return s.strip() + "\n"


def slug(title: str) -> str:
    t = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")
    return t[:60].rstrip("-")


# a new file starts at any of these lines
CUT = re.compile(
    r"^(## .+|### Blueprint \d+[A-Z]? .+|#### Blueprint \d+[A-Z] .+|### Reference GPUI Code Snippets.*|"
    r"#### Complete .+Icon Sheet.*|PHASE \d+|### [AB]\. .+)$"
)


def main() -> int:
    md = to_markdown(SRC.read_text(encoding="utf-8"))
    parts: list[tuple[str, list[str]]] = [("Overview", [])]
    for line in md.splitlines():
        if CUT.match(line):
            title = line.lstrip("#").strip()
            parts.append((title, [line if line.startswith("#") else f"## {line}"]))
        else:
            parts[-1][1].append(line)
    # a PHASE line is followed by its title line; fold it into the heading
    tidy = []
    for title, body in parts:
        if re.fullmatch(r"PHASE \d+", title):
            rest = [l for l in body[1:] if l.strip()]
            if rest:
                title = f"{title} {rest[0]}"
                body = [f"## {title}"] + body[1:]
        tidy.append((title, body))
    OUT.mkdir(exist_ok=True)
    for old in OUT.glob("*.md"):
        old.unlink()
    index = [
        "# Blueprint sections",
        "",
        f"Generated from `docs/gpui-rewrite-plan.html` by `spectrum-native/tools/split_blueprint.py`.",
        "Don't edit these files; edit the HTML and run the script. Read only the sections you need.",
        "",
        "| File | Section | ~tokens |",
        "|---|---|---|",
    ]
    for n, (title, body) in enumerate(tidy):
        text = "\n".join(body).strip() + "\n"
        if len(text) < 40:
            continue
        name = f"{n:02d}-{slug(title)}.md"
        (OUT / name).write_text(text, encoding="utf-8")
        index.append(f"| [{name}]({name}) | {title[:90]} | {len(text) // 4000 + 1}k |")
    (OUT / "README.md").write_text("\n".join(index) + "\n", encoding="utf-8")
    print(f"{len(index) - 7} sections written to {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
