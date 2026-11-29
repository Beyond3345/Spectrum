#### Complete App-Wide UI Line-Icon Sheet (64 SVGs → `assets/icons/ui/*.svg`)

All **92 custom line-based SVGs** (64 UI + 28 brand/engine) share an identical `24×24` viewBox,
`1.8px` uniform stroke, and `stroke="currentColor"` (pure GPUI `usvg`/`resvg` geometry).
Stored in `spectrum-native/assets/icons/` (and mirrored in `spectrum-v3-icons/`):

Directory | Used For | Exact Filename Mapping |

`assets/icons/app/` | App Icon & Windows Installer | `app-icon.png`, `icon.png`, `icon.icns` (macOS), `icon.ico` (Win32) |

`assets/icons/brands/` | Providers, Agents, MCP & Engines | `openai`, `anthropic`, `gemini`, `openrouter`, `deepseek`, `moonshot`, `glm`, `qwen`, `meta`, `ollama`, `ollama-cloud`, `custom`; `agent-*` (12 agents) + `mcp`; `engine-latex`, `engine-typst`, `engine-markdown` |

`assets/icons/ui/` | Settings (All 18 Panes) | `appearance`, `shortcuts`, `system`, `editor`, `engines`, `grammar`, `snippets`, `diagram`, `folder`, `checkpoint`, `github`, `providers`, `models`, `agent`, `personas`, `skills`, `search`, `zotero` |

`assets/icons/ui/` | Editor Toolbar, Sidebar & PDF | Toolbar: `insert`, `figure`, `table`, `diagram`, `jyutping`, `insights`, `grammar`, `tools`, `assistant`, `agent`, `compile`, `checkpoint`. Sidebar/Files: `home`, `all-projects`, `folder`, `folder-open`, `archive`, `file-text`, `file-bib`, `file-diagram`, `file-image`, `outline`, `todo`, `research`. PDF/Tools: `pdf-outline`, `pdf-present`, `pdf-zoom-in`, `pdf-zoom-out`, `pdf-fit`, `pdf-note`, `download`, `logs`, `review`, `github`. |

`assets/icons/ui/` | Diagram Composer (9 Modes + Tools) | `composer-circuits`, `composer-structures`, `composer-vectors`, `composer-flow`, `composer-plots`, `composer-forms`, `composer-tikzcd`, `composer-mermaid`, `composer-symbols`; tools: `tool-wire`, `tool-grid`, `tool-annotate`. |

Workspace & Navigation (10)

home

all-projects

folder

folder-open

-

archive

-

sidebar

-

-

-

layout-editor

-

layout-split

-

-

layout-pdf

-

search

File Types & Sidebar Tabs (8)

-

-

file-text

-

-

file-bib

file-diagram

file-image

-

-

-

outline

todo

-

research

cite

Editor Toolbar & Compile (12)

-

-

insert

figure

-

-

-

-

table

diagram

-

jyutping

-

-

-

insights

-

grammar

tools

assistant

agent

compile

checkpoint

PDF Preview & Tools Sub-tabs (10)

-

-

-

-

pdf-outline

-

-

pdf-present

-

-

-

pdf-zoom-in

-

-

pdf-zoom-out

pdf-fit

pdf-note

-

download

-

logs

review

github

Settings Panes (18 Panes) (12)

settings

appearance

-

-

-

-

shortcuts

system

-

-

-

editor

engines

snippets

providers

models

personas

skills

zotero

Diagram Composer Modes & Tools (12)

-

-

composer-circuits

-

-

composer-structures

-

-

-

composer-vectors

composer-flow

composer-plots

-

-

composer-forms

-

-

-

-

composer-tikzcd

composer-mermaid

composer-symbols

tool-wire

-

-

-

-

tool-grid

-

-

tool-annotate
