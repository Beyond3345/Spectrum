### Blueprint 9 — Consolidated Diagram Composer Studio (5 Deep Domain Composers — `9c`–`9e`)

2.8.1's 23.3k LOC across 9 overlapping modes (`circuitikz`, `structures`, `vectors`, `pgfplots`, `form`, `tikz`, `tikzcd`, `fletcher`, `mermaid`) is consolidated into **5 powerful, extensible domain studios** with unified GPUI canvas + parametric inspector + **bidirectional `Draw ↔ Code` sync** (pasting or editing code in Code parses directly onto the interactive canvas while preserving custom raw lines verbatim) + live SVG/PDF preview, and dual LaTeX/Typst output:

Kept Composer (5) | Absorbs from 2.8.1 | Deleted Silos | v3.0.0 Capability Extensions (Fixing 2.8.1 Limits) |

**9A. Circuits** | `circuitikz` | — | Snap-grid 2D GPUI canvas, orthogonal wire auto-routing + junction dots, multi-pin ICs/op-amps/MOSFETs/logic, node voltage & branch current annotations, MU Style / IEEE / IEC sets, reusable sub-circuits, CircuiTikZ + Typst CeTZ/Zap output. |

**9B. Structures & Mechanics** | `structures` + `form/{mohr, gate, manometer, tank, floating}` | `form` (mechanics) | 3 unified tabs: Beams/Frames/Trusses (live reactions + AFD/SFD/BMD/Deflection + interactive section-cut probe), 2D/3D Mohr's Circle, and editable Fluid Statics (gates, manometers, tanks, buoyancy). |

**9C. Maths & Geometry** | `vectors` + `form/{conics, transformation, venn}` + `tikzcd` | `form` (maths), `tikzcd` | 2D & 3D (`tikz-3dplot`) vectors & Euclidean constructions, auto angle/length ticks, Conics, live 2×2 linear transformation grid warp + eigenvectors, Venn/probability trees, and Commutative Diagrams (`tikz-cd` / Typst `fletcher`). |

**9D. Plots & Data** | `pgfplots` | — | Interactive Scientific Plot Studio: CSV/TSV table column preview, all 9 series types + **Log/Semilog/Bode**, **multi-panel `groupplot`**, **3D surfaces & contours (`addplot3`)**, histograms/box-plots, click-to-place tangent/area/line annotations, `pgfplots` + Typst `lilaq`/`cetz-plot`. |

**9E. Graphs & Flow** | `tikz` + `fletcher` + `mermaid` | `tikz`, `fletcher`, `mermaid`, `form/test` | Unified node-and-edge canvas for Flowcharts, State Machines/Automata, Control Block Diagrams, Trees & Sequence diagrams with orthogonal/curved port routing, swimlanes, and 1-click TikZ / Fletcher / Mermaid output. |
