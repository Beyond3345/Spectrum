## Spectrum of Colours Theme & Native UI Simplification Matrix

Binding Design & Parity Addendum (For Active Opus 5.5 Build — Explicit Written Spec)

- **Usability & Writing Focus First — Calm Pastel / Muted Colours:** Do **not** put vibrant rainbow gradients on primary action buttons like **Compile** (it pulls focus away from the manuscript). Use a calm, solid mono/pastel accent fill (Slate Mono L `#3b6ea5` / D `#4c7fb5`) for Compile and primary buttons; keep editor chrome colours **soft, pastel, and low-saturation** so colours orient subtly without distracting from writing.

- **Full v2.8.1 Feature Parity:** Target **100% of Spectrum v2.8.1's features** (tracked in `FEATURE_PARITY.md`) — no features may be omitted in v3.0.0 except the 4 items explicitly removed by the user on 29 Nov (1.10 migration notice, Change template / template transfer, PDF parsers, Export to Word).

- **Line-Based Iconography Everywhere + 106 Custom Line SVGs:** Use crisp, uniform-stroke (`1.8px`) **line-style vector icons** across the entire app — engines (LaTeX, Typst, Markdown), file types, folders, Home, All Projects, Archived, Sources, all 18 Settings panes, toolbars, setup cards, Diagram Composer tools, and AI providers/agents. Load the **106 pre-built custom line-based SVGs** from `assets/icons/brands/*.svg` (28 brand/engine marks: 12 model providers, 13 agents/MCP, 3 document engines) and `assets/icons/ui/*.svg` (78 workspace, file, toolbar, Settings, and Diagram Composer icons) synced from `spectrum-v3-icons/`. Reserve plain coloured circle dots strictly for user **Tags** and status dots.

- **Redesigned Spectrum 3.0.0 App Icon:** Use the finalised transparent icon assets in `assets/icons/app/` (synced from `spectrum-v3-icons/`: slimmer original document proportions, pastel lines, subtle prismatic aura) across the app, macOS bundle (`icon.icns`), and branded Windows installer (`app-icon.png` + `icon.ico`).

- **Top-Left Logo & Version Beside Settings (No "Spectrum 3.0.0" in Titlebars):** Never include the version number (`3.0.0`) in the top-left of window titlebars. Show the **Option C line-squircle Spectrum mark** (`assets/icons/ui/spectrum-mark.svg`, `19×19px`: line squircle + inner folded page + 4 pastel Spectrum bars in Spectrum mode, monochrome `currentColor` in Simple mode) + **`Spectrum`** (without version number) beside the project/breadcrumb title, and always place the app version number (`3.0.0`, via `env!("CARGO_PKG_VERSION")`) **right-aligned inside the bottom-left `Settings` row** (`⚙ Settings    3.0.0`) in both the Workspace and Projects Home sidebars.

- **Keep the General Sectional Layout & Collapsible File Folders:** Retain the 2.8.1 spatial mental model — collapsible Left Sidebar with **Files / Research / To-dos** tabs at top, collapsible **Outline** docked at the **bottom-left** (above Settings), **Editor on the left**, **PDF on the right**, and toggleable Tools/Assistant/Agent panels. In the Files tree, **`diagrams/`, `figures/`, and all subdirectories must remain collapsible/hideable folder nodes** with disclosure chevrons (never flattened paths) so images and diagrams never clutter the file list.

- **Projects Home Sidebar, Unified Card Sizing, Clean Context Menus & Directory Switcher:** Keep the **nested collapsible directory/folder tree** directly inside the Projects sidebar under **Home** and **All Projects** (with per-folder project counts), preserve full 2.8.1 **Customise Folder** colour/symbol/emoji options (with coloured line-style folder icons), and keep a dedicated **Archived** sidebar row. In Grid view, **folder tiles and project cards must share identical card dimensions and 3-row rhythm** (matching `width × 0.56` top hero/thumbnail area, title + badge row, and meta + `…` row) so folders and projects align seamlessly. Keep the right-click folder context menu compact (**no inline Colour list** — all colour/symbol/emoji choices live inside `Customise Folder…`). In the workspace header's Project Switcher, provide a directly clickable **Go to Home** action alongside **directory-relative navigation** (`Back to <current folder>`, `↑ Up to <parent folder>` / `cd ..` stepping up ancestor folders to browse siblings, plus an optional `Browse Home ›` submenu).

- **First-Run Setup Page (`1e`):** Split the Engines step into **3 equal side-by-side cards** for **LaTeX**, **Typst**, and **Markdown** (each with its line-based engine icon and status), and split the optional AI step into **2 equal side-by-side cards** for **Models & Providers** (`Settings › Providers`) and **Local Agents & MCP** (`Settings › Agents`).

- **Reference Helper & Citation Standard Switcher (`7b`):** Keep the quick-model **Reference Helper** distinct from the Research / Claims Ledger panel, and include: (1) a **source/entry type selector** (`@article`, `@inproceedings`, `@book`, `@online`, `@misc`, etc.), (2) a **BibLaTeX (Biber) default | BibTeX** format toggle, and (3) a **Citation Standard selector** with **APA 7** as default plus **Harvard**, **IEEE**, **Chicago**, **MLA**, **Vancouver**, **Nature**, **ACS**, and **Springer/LNCS**. Switching standards automatically locates the document's bibliography `\usepackage` / preamble block (or Typst `#bibliography(..., style: ...)`), rewrites it for the chosen standard, and **removes stale/conflicting bibliography code** from the previous standard (e.g. old `natbib`/`cite`/`\bibliographystyle` or old `\DeclareLanguageMapping{...}{...-apa}` lines) in a single undoable edit.

- **Auto-Sweep External Compiler Working Files into `.spectrum/tex-build/` (Sync-Safe Naming):** When a project is opened or when the user/app refreshes the project folder (never mid-compile), detect TeX working/auxiliary files left in the project directory by external compilers (`.aux`, `.log`, `.bbl`, `.blg`, `.bcf`, `.run.xml`, `.fls`, `.fdb_latexmk`, `.out`, `.toc`, `.lof`, `.lot`, `.synctex.gz`, `.nav`, `.snm`, `.vrb`, `.idx`/`.ind`/`.ilg`, `.glo`/`.gls`/`.glg`, `.xdv`, etc.) and automatically move them into `<project>/.spectrum/tex-build/<rel-path>` (replacing stale copies) so the project folder stays clean. **Never name any folder or file `aux`** (or `CON`, `PRN`, `NUL`, `COM0`–`COM9`, `LPT0`–`LPT9`, `.lock`, `_vti_`, `desktop.ini`, leading/trailing spaces, or trailing dots) because Windows/NTFS and cloud sync services (OneDrive, SharePoint, Dropbox, iCloud) reject them. If a legacy `.spectrum/aux/` directory exists, automatically migrate its files into `.spectrum/tex-build/` and remove `.spectrum/aux/`. Guard against active external writes (skip files modified <2 s ago, locked files, symlinks, and Git-tracked files), with a toggle in Settings › Projects (default on), and unit-test every internal `.spectrum/` path against the sync-safe validator.

- **Template Style-Guide Conformance Audit (`docs/LATEX_STYLE.md` & `docs/TYPST_STYLE.md`):** Review and update **all bundled templates** in `templates/` (LaTeX, Typst, and Markdown) so every non-venue template strictly conforms to the latest 14-point checklist in `docs/LATEX_STYLE.md` and 12-point checklist in `docs/TYPST_STYLE.md` (Australian English `en-AU`, A4 / 25 mm margins, ordered preamble groups with aligned comments, Biber APA + `AuthorYear` keys, `siunitx`, `booktabs`, `\cref` / `@label`, `alt-text.typ` PDF/UA-1, zero `@preview` outside `diagrams/`, offline-clean compile with Tectonic & Typst 0.15.1 + Pandoc 3.14), and port `apps/backend/test/templates.test.js` into Rust CI tests.

- **Extensible 18-Source Academic Research Aggregator & User-Pinned Pills (`7b`, `Settings › Search & Web`):** Expand the Research panel beyond the 5 default sources (OpenAlex, Semantic Scholar, arXiv, Crossref, PubMed) with **8 additional zero-key academic APIs** (DBLP, Europe PMC, INSPIRE-HEP, DOAJ, ERIC, HAL, DataCite/Zenodo, Open Library) and **5 optional API-key sources** (NASA ADS, CORE, IEEE Xplore, Springer Nature, Scopus — keys stored in Keychain / DPAPI). Let users choose and reorder which sources are **pinned** as quick pills in `Settings › Search & Web` (`researchPinnedSources`), plus provide a compact `+ Sources ▾` popover with Discipline Presets in the Research panel.

- **Diagram Composer Consolidation — Visual UI First + Bidirectional `Code ↔ Canvas` Sync + `siunitx` Default (9 Fragmented Modes → 5 Deep Interactive Studios):** Because hand-writing raw TikZ, CircuiTikZ, and `pgfplots` is difficult, **every composer must be visual direct-manipulation first** with a unified 3-zone layout (left searchable draggable/clickable part & tool palette, centre interactive 2D GPUI dot-grid/plot canvas + floating zoom/snap controls + bottom live compiled preview, right contextual selected-item inspector, and generated code tucked into a toggleable Code tab). **Two-way `Code ↔ Canvas` sync is required:** pasting or editing code in the Code tab (even external CircuiTikZ/TikZ/`pgfplots`/Typst/Mermaid code with no `spectrum-diagram v1` trailer) must parse supported elements straight onto the interactive Draw canvas so the user can drag, reconnect, and edit them visually, while preserving any unsupported custom raw lines verbatim as passthrough blocks (never silently dropped). Default value fields to **`siunitx` formatting** (accepting verbatim `\qty{10}{\kilo\ohm}` and auto-formatting typed values to `\qty{...}{...}` per `LATEX_STYLE.md`, with a raw toggle). Retire 2.8.1's fragmented silos (`form`, `tikzcd`, `fletcher`, `mermaid`, standalone `tikz`, and debug `form/test`) and consolidate into **5 powerful visual composers** in `spectrum-diagram`: **(1) Circuits**, **(2) Structures & Mechanics** (beams/trusses/BMD-SFD-AFD + Mohr's circle + fluid statics), **(3) Maths & Geometry** (2D/3D vectors, parent-child constructions, conics, 2×2 matrix transforms, Venn, commutative diagrams), **(4) Plots & Data** (visual series/axis/annotation builder + CSV column preview + Bode/semilog, `groupplot`, 3D surfaces/contours, histograms), and **(5) Graphs & Flow** (drag-and-drop flowcharts, state machines, block diagrams, swimlanes → TikZ/Fletcher/Mermaid). Every legacy 2.8.1 `spectrum-diagram v1` file still opens cleanly by routing into its parent composer.

- **Theme-Aligned Scope Gutter & New v3.0.0 Default Editor Themes (`2c` / `2e`):** Scope Gutter bar colours must **change with the active `EditorTheme`** and match its syntax hues (just as 2.8.1's green gutter bar matched green commands) so nesting alignment is visually unified across **LaTeX, Typst, and Markdown** in every theme. Keep 2.8.1's original palette verbatim as **`Spectrum Light Classic`** / **`Spectrum Dark Classic`**, and craft a new **`Spectrum Light`** / **`Spectrum Dark`** (v3.0.0 default) whose syntax tokens and scope-gutter rails are co-designed for v3.0.0's calm pastel visual identity (4.5:1 text contrast on `bg-code`).

- **Discoverable Command Palette Trigger in Main Header:** Never hide the Command Palette behind a keyboard shortcut alone. Place a clickable search/command pill (`🔍 Search commands & files… ⌘⇧P`, `Ctrl+Shift+P` on Windows) directly in the top window header of both the **Main Workspace** and **Projects Home** pages so mouse users can launch any command or jump to any file in one click.

Spectrum's visual soul is its **12-area colour wheel** (from `apps/frontend/src/app/palette.json`),
the **6-hue prism gradient** (`#f05747 → #f1a33c → #f8d84a → #6cdb6c → #3b82f7 → #b260eb`),
clean macOS-native rounded panels (`16px` panel / `12px` card / `10px` control radii),
optional window vibrancy, and WCAG AA contrast in both Light and Dark modes.
All 12 area tokens must be ported verbatim into `spectrum-theme` as strongly typed Rust structs.

1. Projects
L #d23855 • D #ff8893

2. Editor
L #c45001 • D #fe8f5b

3. Assistant
L #9e6a04 • D #e8a127

4. References
L #7f7703 • D #c0b529

5. Composer
L #438303 • D #86c660

6. Circuits
L #03845f • D #2cce99

7. Structures
L #0a8282 • D #10caca

8. Vectors
L #067fa1 • D #00c3f5

9. Flow
L #0073df • D #7ab4fe

10. Plots
L #7361e4 • D #a9a5ff

11. Forms
L #a34ec6 • D #d592f2

12. Symbols
L #6e6e73 • D #a1a1a6

### Must-Keep Signature Feature: Nested Environment & Scope Gutter Bars

In Spectrum 2.8.0 (`apps/frontend/src/editor/latexEditor.ts` lines 211–263), the editor gutter renders
**vertical coloured scope bars** beside the line numbers & fold chevrons to visually separate nested
environments, functions, and loops (e.g. `document` → `enumerate` → `align*`).
**This multi-colour nested scope differentiation MUST be kept in `spectrum-editor`** (and extended
to Typst blocks `{...}`/`[...]`/`#for`/`#if` and Markdown fences),
**but the exact bar styling and colour progression do not need to copy 2.8.0 verbatim** — Opus 5.5 can design
a cleaner, more cohesive Spectrum progression that matches the v3.0.0 UI:

Flexible GPU Gutter Design & Behaviour

- **Visual craft:** Crisp rounded vertical rails (e.g. `2–2.5px` wide, `2–3px` gap, up to `8` nesting depths) rendered directly on the GPU canvas — can use subtle top/bottom end-caps or soft glow on the active scope.

- **Nesting calculation:** Strip comments first; track open/close scopes per line in an incremental `Vec<u8>` depth table cached by `buffer_version` (<0.2ms).

- **Theme-coupled colours (gutter matches syntax):** Scope Gutter bar hues must follow the active `EditorTheme` (never one static global palette across all 25+ themes), deriving each depth's colour from the active theme's own syntax roles (`command`, `environment`, `argument`, `bracket`, `math`, `cursor`) so the gutter visibly aligns with the highlighted code in **LaTeX, Typst, and Markdown**. Preserve 2.8.1's original theme verbatim as **Spectrum Light Classic** / **Spectrum Dark Classic**, and make the new calm pastel-aligned **Spectrum Light** / **Spectrum Dark** the v3.0.0 default.

- **Interactive polish:** Boost opacity (e.g. 85–95%) on the cursor's innermost active scope while keeping outer scopes softer (45–55%), and support click-a-bar to jump to its matching opening/closing line.

Recommended 6-Hue Optical Spectrum Progression

**d0** Coral Red — L `#d23855` / D `#ff7b86`

**d1** Warm Amber — L `#c46d01` / D `#f5b82e`

**d2** Emerald Green — L `#2f9e44` / D `#52d67a`

**d3** Cerulean Cyan — L `#067fa1` / D `#22c3f5`

**d4** Flow Blue — L `#0073df` / D `#62a8ff`

**d5** Spectrum Violet — L `#894ec6` / D `#c084fc`

### Unified Toolbar & Chrome Pastel Spectrum Palette (Non-Distracting, Writing-First)

In 2.8.x (`EditorPage.tsx` lines 3850–3920), toolbar icons used high-saturation Apple system colours out of order.
For v3.0.0, re-map every toolbar button, sidebar tab, and Tools sub-tab into a **calm, desaturated pastel Spectrum**
(Warm = Authoring → Cool = Inspection/Tools/AI) that orients the eye gently without competing with the manuscript.
Primary action buttons like **Compile** use a calm solid mono fill (**Slate Blue** L `#3b6ea5` / D `#4c7fb5`, white text) rather than a rainbow gradient:

1. Insert
L #b85d63 • D #e5989b

2. Figure
L #b37242 • D #e6aa7c

3. Table
L #9c7d36 • D #dec27a

4. Diagram
L #46855a • D #8cc99e

5. Jyutping
L #3b827a • D #7ecbc2

6. Insights
L #3e7e99 • D #82c4de

7. Grammar
L #4773b5 • D #8eb6e8

8. Tools
L #6565ad • D #a8a6e6

9. Assistant
L #7e5ca8 • D #c2a3e6

10. Agent
L #9c5885 • D #dfa0c8

UI Surface |
Ordered Left-to-Right Pastel Spectrum Mapping (v3.0.0) |
Coherence Logic |

**Editor Toolbar — Left (Insert & Create)** |

1. Insert (+) · Dusty Coral (#b85d63 / #e5989b)
2. Figure · Soft Apricot (#b37242 / #e6aa7c)
3. Table · Muted Ochre (#9c7d36 / #dec27a)
4. Diagram · Sage Green (#46855a / #8cc99e)
5. Jyutping · Seafoam Teal (#3b827a / #7ecbc2)
|
Calm, desaturated **Dusty Coral → Apricot → Ochre → Sage → Seafoam** arc; 12% tinted background when active. |

**Editor Toolbar — Right (Inspect & AI)** |

6. Insights · Mist Cyan (#3e7e99 / #82c4de)
7. Grammar · Slate Blue (#4773b5 / #8eb6e8)
8. Tools · Periwinkle (#6565ad / #a8a6e6)
9. Assistant · Lavender (#7e5ca8 / #c2a3e6)
10. Agent · Muted Orchid (#9c5885 / #dfa0c8)
|
Continues gently into **Mist Cyan → Slate Blue → Periwinkle → Lavender → Orchid**; keeps the manuscript text visually dominant. |

**Primary Action (Compile Split Button)** |

Compile · Calm Slate Mono (L #3b6ea5 / D #4c7fb5)
|
Solid mono accent (or user's muted accent) — **never** a vibrant rainbow gradient; subtle progress indicator only while compiling. |

**Left Sidebar Tabs + Bottom-Left Outline** |

Files · Dusty Coral (#b85d63 / #e5989b)
Research · Seafoam Teal (#3b827a / #7ecbc2)
To-dos · Soft Lavender (#7e5ca8 / #c2a3e6)
Bottom-Left: Outline · active file
|
Matches 2.8.1's exact 3-tab sidebar (**Files / Research / To-dos**) with **Outline** docked persistently at the bottom-left (collapsible, above Settings) so files and headings stay visible together. |

**Tools Panel Sub-tabs** |

Logs · Soft Apricot (#b37242 / #e6aa7c)
Review · Sage Green (#46855a / #8cc99e)
Versions · Seafoam Teal (#3b827a / #7ecbc2)
GitHub · Periwinkle (#6565ad / #a8a6e6)
|
Soft pastel **Apricot → Sage → Seafoam → Periwinkle**; compile errors/warnings still use clear semantic red/amber badges. |

**Settings Sidebar (5 Groups, 18 Panes)** |

General (Rose/Red)
Writing & Editor (Orange/Amber)
Workspace & Sync (Emerald/Teal)
AI & Agents (Cyan/Blue)
Research & Import (Indigo/Violet)
|
Unifies all 18 active panes from `settingsNav.ts` (Document Parsers pane removed by user) into a smooth top-to-bottom 5-band Spectrum gradient with live keyword search auto-collected from field definitions. |

**Simple Mode Fallback** |
`ColourStyle::Simple` collapses all toolbar/sidebar icon hues to neutral `theme.text_secondary` while keeping the Editor Scope Gutter bars and semantic error/warning colours active. |
Preserves 2.8.0's clean monochrome option for users who prefer minimal chrome. |

### UI Simplification Matrix: What to Keep Faithful vs. Redesign Simpler

Replicating every complex HTML/CSS layout pixel-for-pixel in GPUI wastes months without improving the user experience.
Follow this explicit design contract so Opus 5.5 builds a **modern, cohesive, smooth native UI** while avoiding web-widget quagmires:

Area / Feature |
Decision |
Target GPUI Design (Simpler & More Native) |

**Workspace Shell & Calm Spectrum Chrome** |
Keep Faithful |
Preserve the general 2.8.1 layout: collapsible Left Sidebar (**Files / Research / To-dos** tabs at top + collapsible **Outline** docked at the **bottom-left** above Settings), **Editor on the left**, **PDF on the right**, rounded panels, and a **calm solid mono/pastel Compile split button** (no loud rainbow gradient on Compile). Use softer pastel mono hues across toolbar icons so writing stays the visual focus; individual buttons and toolbars may be reorganised for cleaner native ergonomics. |

**Code Editor** |
Upgrade |
Zed-style ultra-crisp GPU canvas: gutter line numbers + fold chevrons + Spectrum Scope Gutter bars + diagnostic dots, inline ghost-text AI autocomplete, crisp inline diff hunks, floating hover/completion popover, Command Palette (`Cmd+Shift+P`) & Quick Open (`Cmd+P`), all **25 built-in editor themes** (`editorThemes.ts`) + 4 bundled mono fonts (`JetBrains Mono`, `Fira Code`, `IBM Plex Mono`, `Source Code Pro`). |

**PDF Preview** |
Upgrade |
Continuous smooth-scroll GPU viewport with floating pill toolbar (zoom, page jump, light/dark/sepia invert, SyncTeX jump pulse, sticky-note sidebar list instead of complex draggable DOM popups). |

**Diagram Composer (5 Consolidated Studios)** |
Visual UI First |
**The whole point of Diagram Composer is visual direct manipulation so users never have to hand-write raw TikZ / CircuiTikZ / pgfplots.** Consolidate 2.8.1's 9 fragmented modes into **5 rich interactive GPUI visual studios** (Circuits, Structures & Mechanics, Maths & Geometry, Plots & Data, Graphs & Flow) with drag-and-drop snap-grid canvases, clickable part/tool rails, and visual property inspectors. Keep generated LaTeX/Typst/Mermaid code in a secondary toggleable Code tab rather than making code the primary interface. |

**AI Chat & Agent Workspace** |
Simplify |
Clean native thread view using `pulldown-cmark` → GPUI blocks (headings, lists, syntax-highlighted code blocks, collapsible tool-call cards, inline Apply/Reject diff cards). Render display math via fast background Typst-to-SVG cache instead of porting KaTeX. |

**Settings & Preferences** |
Simplify |
Dedicated two-column native Settings window (or full tab): left category rail with Spectrum-coloured icons, right flat scroll list of uniform labelled rows (toggle, dropdown, text input, action button). No nested sheets-on-sheets. |

**Insert Table / Figure / Symbols** |
Simplify |
Fast keyboard-first modal palettes: searchable Symbol grid (grouped by category), Insert Figure file picker + caption/label form, Insert Table dimensions + CSV/TSV paste → LaTeX/Typst generator. |

**Projects Home & Templates** |
Keep Faithful |
Clean list/grid of local project folders with search, tags/folders, "New" button (`--new-fill`), Template gallery, arXiv ID import, Overleaf `.zip` import, and Typst Universe browser. |

Section 03B
