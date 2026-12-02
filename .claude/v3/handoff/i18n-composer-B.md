# i18n-composer-B handoff

Part B: circuits, structures, graphs, tikzcd, venn into zh-TW. Branch worktree-agent-aff6731605828d071
(main c33f0379 merged in, so part A's frame is in). DONE: fmt, clippy and tests clean.

- `crate::i18n::words::<K>(en)`: en-AU text → the UI's words when it is one of `K`'s en-AU texts,
  else unchanged. Used for tables of choices and the catalogue's JSON; literals use `t`/`tf`.
  `i18n::catalogue` now falls back to `diagram::circuits` (part names, groups, sets, liquids).
- Circuits (393 keys): parts, groups, options, liquids/levels, inspector, Style, symbol sets, parse
  errors. English part name kept as a palette alias. Test `every_catalogue_word_reads_in_zh_tw`.
  A new sub-circuit's default label ("Sub-circuit 1") stays English: stored data.
- Structures (150): tabs, palette, inspector, Style, live solver. The solve's status stays en-AU in
  the code's heading (`Status::text`) and shows from `Solution::shown`; template starter titles go
  through `catalogue`.
- Graphs (83), tikzcd (39, new area), venn (28, new area). Venn's UI is part C's form preset: its
  REGIONS/SHADES/LABEL words have `diagram::venn` keys for C to route through `words`.
- Mermaid template labels and tikz-cd starter cards aren't shown anywhere yet: left English.
- `tests/snapshot.rs` finds the resistor by its title in the snapshot locale.
