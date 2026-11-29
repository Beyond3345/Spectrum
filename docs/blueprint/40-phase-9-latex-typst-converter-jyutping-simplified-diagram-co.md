## PHASE 9 LaTeX ↔ Typst Converter, Jyutping & Simplified Diagram Composer
LaTeX ↔ Typst Converter, Jyutping & Simplified Diagram Composer
Crates: spectrum-convert, spectrum-diagram

#### Exact Implementation Steps

- **LaTeX ↔ Typst Converter (`spectrum-convert`):**

- Port Spectrum's region-aware conversion pipeline (`toTypst` / `toLatex`), leveraging the Rust `typst-syntax` crate directly (already used in `native/typst-syntax`) and Tree-sitter LaTeX AST.

- Preserve labels, cross-references, citations, math equations, figures, and tables; automatically run a verification compile on the converted project and report any warnings.

- **Cantonese Jyutping (`jyutping.rs`):**

- Port `xjyutping` preamble injection / compile-time ruby annotation hook and bundle the 6 Chinese fonts so Cantonese documents compile identically to Spectrum 2.8.

- **Consolidated 5-Studio Diagram Composer (Sessions `9c`, `9d`, `9e` — `spectrum-diagram`):**

- Retire 2.8.1's fragmented standalone silos (`form`, `tikzcd`, `fletcher`, `mermaid`, basic `tikz`, and debug `form/test`) and consolidate into **5 deep, extensible domain composers** in a secondary GPUI window (all legacy `spectrum-diagram v1` files automatically route into their parent composer):

• `9c` **Circuits:** 2D GPUI snap-grid canvas, searchable draggable component palette, orthogonal wire auto-routing + junction dots, multi-pin ICs/op-amps/MOSFETs/logic, **per-component capability audit** (audit every part in `catalogue.json` with explicit `hasPolarity` / `canInvert` / `canMirror` flags so Flip polarity and Invert are **hidden** on non-polarised/symmetric components like plain resistors, non-polarised capacitors, inductors, fuses, lamps, and switches), **IC package pin numbers (`pinNumbers`)** on every component that can be accessed through an IC package (MOSFET/BJT arrays like CD4007UB, op-amps, logic gates, comparators, regulators, optocouplers, transformers, custom IC blocks, and even 2-terminal parts in resistor/diode/switch arrays — e.g. `G: 6`, `S: 7`, `D: 8` or `Pin 1 / Pin 2` — with a display toggle for Terminal letters (G/D/S, +/−) | IC pin numbers (6/7/8) | Both, positioned via collision-free lead anchors), voltage/current annotations (use `#[serde(default)]` on `Mark.text: String` so flipping polarity/side on a battery with empty voltage text never panics — fixing 2.8.1's `panels.tsx:229` crash — and legacy 2.8.1 files with `{"dir":"<"}` load cleanly), **`siunitx` value formatting by default** (accepts raw `\qty{10}{\kilo\ohm}` and auto-formats typed units to `\qty{...}{...}` per `LATEX_STYLE.md`), MU Style/IEEE/IEC symbol sets, reusable sub-circuits, dual CircuiTikZ + Typst CeTZ/Zap output.

• `9d` **Structures & Mechanics + Maths & Geometry:** Structures & Mechanics (Beams/Frames/Trusses + live reactions/AFD/SFD/BMD/Deflection + section-cut probe + 2D/3D Mohr's circle + editable Fluid Statics); Maths & Geometry (2D/3D vectors, parent-child constructions, auto angle/length ticks, conics, live 2×2 matrix warp + eigenvectors, Venn/probability trees, and Commutative Diagrams).

• `9e` **Plots & Data + Graphs & Flow:** Plots & Data (CSV/TSV preview, all 9 series + Log/Semilog/Bode, `groupplot`, 3D surfaces/contours, histograms, interactive tangent/area annotations, `pgfplots` + Typst `lilaq`); Graphs & Flow (flowcharts, state machines, control block diagrams, swimlanes, 1-click TikZ / Fletcher / Mermaid output).

- **Bidirectional `Code ↔ Canvas` Sync (`parse.rs`):** Typing or pasting code into the Code tab (including hand-written or external CircuiTikZ `\draw ... to[...]`/`node`, TikZ vectors/nodes/edges, `pgfplots` `axis`/`\addplot`, `stanli`/beam macros, `tikz-cd`, Typst CeTZ/Zap/Lilaq/Fletcher, or Mermaid diagrams with no `spectrum-diagram v1` trailer) parses supported primitives onto the live Draw canvas (debounced ~250 ms) so users can visually reposition, rewire, and tweak properties. Unrecognized custom raw lines are preserved verbatim as passthrough blocks with a subtle badge (`+ N raw lines preserved`) so pasting external code never drops hand-crafted TeX/Typst tweaks.

- **Concrete `spectrum-diagram` Architecture (How to Build It):**

• Root-cause fix over 2.8.1: 2.8.1's `fileFormat.ts` detached the canvas permanently whenever the file's SHA-256 hash differed from generated code. In v3.0.0, a hash mismatch or missing trailer triggers `parse::auto_detect_and_parse(code)` into a unified `SceneGraph` IR (structured elements + `Vec<RawBlock>` verbatim passthroughs), keeping Draw and Code permanently in sync. Syntax errors while typing pause canvas updates (keeping the last valid scene) with a quiet inline badge.

• Module layout: `format.rs` (v1 trailer + legacy 9-mode router), `units.rs` (`siunitx` default on, verbatim `\qty{...}{...}` pass-through), `canvas/` (single 120 Hz GPUI `DiagramCanvas` element with pan/zoom, snap grid, orthogonal wire auto-routing, port hit-testing, marquee select, undo/redo, and embedded 2.8.1 `catalogue.json` + symbol geometry in `assets/diagram/`), `studios/{circuits,structures,maths,plots,graphs}/{model,parse,codegen,render,inspector}.rs`, `preview.rs` (debounced `spectrum-compile` + `spectrum-pdf` 1-page GPU raster), and `window.rs` (secondary GPUI window emitting `DiagramEvent::Insert` directly to `WorkspaceView`, replacing 2.8.1's `BroadcastChannel`).

- Preserves 2.8.1's exact `spectrum-diagram v1` magic trailer format and one-click "Insert into Document".

#### Definition of Done

Sample LaTeX paper converts to Typst (and back) and compiles with zero lost labels/citations; Jyutping sample compiles with ruby annotations.
All 5 visual direct-manipulation Diagram Composer studios (Circuits, Structures & Mechanics, Maths & Geometry, Plots & Data, Graphs & Flow) open in a secondary window with drag-and-drop canvases, bidirectional `Code ↔ Canvas` sync (pasted code reflects and is editable on the canvas), `siunitx` value formatting by default, live compiled previews, and one-click Insert into the document.
