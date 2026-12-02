# i18n-composer-C handoff (form, maths, plots in zh-TW)

Branch worktree-agent-ae75129151677c349; main 4e2e35c0 (part B) merged in. Done.

- Uses part B's `crate::i18n::words::<K>(en)` (key with those en-AU words); form's own
  `words` tries `diagram::form` then `diagram::venn` (Venn fields come from venn's tables). Form presets live in a
  LazyLock, so labels are translated when `fields()` builds them; template labels carry
  `FormField::args` (`Column {i}`, `Shade {name}`). Maths' `Rows::push`, tools, palette and
  commands, and the plots inspector go through it too; one-offs use `t`/`tf`.
- Checks: `every_preset_label_has_a_key`, `every_vector_label_has_a_key`,
  `every_plot_label_has_a_key` fail when a label shows with no key.
- Left in English on purpose: everything written into TikZ/Typst (comments, figure titles,
  working, fluid names, the new text item's "Text", a callout's "Note"), symbols (σx, τxy, g,
  a₁₁, x =), units, TikZ tip names (Stealth, Latex, To, Triangle, Bar), LaTeX sizes (\small).
- Layout: the gate's hinge choices overflowed the inspector; shortened. Plots' Guide tool
  truncated in the six-tool switch; now 參考. Venn's field words are part B's `diagram::venn` now.
- Snapshots looked at (zh-TW, default and narrow, light and dark): mohr, gate, manometer,
  floating, vectors (+selected), conic, transformation, venn, plot (+series selected). The plot
  and extra form shots came from a local, uncommitted edit of tests/snapshot.rs.
