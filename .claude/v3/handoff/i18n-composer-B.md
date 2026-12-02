# i18n-composer-B handoff

Part B: circuits, structures, graphs, tikzcd, venn into zh-TW. Branch worktree-agent-aff6731605828d071
(main with a8b48c40 merged in).

- `crate::i18n::words::<K>(en)`: en-AU text → the UI's words when it is one of `K`'s en-AU texts,
  else unchanged. Used for tables of choices and the catalogue's JSON (part names, groups, options,
  liquids, levels); literals at call sites use `t(K::…)`/`tf`.
- Circuits: done (393 keys). Palette part names, groups, inspector, Style, symbol sets, parse errors.
  English part name kept as a palette alias so search finds it in either language. Test
  `every_catalogue_word_reads_in_zh_tw` fails when a new catalogue word has no key.
  `SETS_FOLD` stays English (the frame matches on it; part A translates it on display).
  A new sub-circuit's default label ("Sub-circuit 1") stays English: it's stored data.
- Next: structures, graphs, tikzcd, venn; then zh-TW snapshots and the scoped checks.
