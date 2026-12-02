# i18n-composer-C handoff (form, maths, plots in zh-TW)

Branch worktree-agent-ae75129151677c349, from main c936e2c1 (contains a8b48c40).

- Form: done. `studios::form::words::<K>(en)` finds the key with those en-AU words (presets live
  in a LazyLock, so labels are translated when `fields()` builds them, not when the preset is
  made). Template labels carry `FormField::args` (`Column {i}`, `Shade {region}`).
  `every_preset_label_has_a_key` fails when a preset gains a label with no key.
- Left in English on purpose: everything written into the TikZ (comments, figure titles,
  working, fluid names in the code), symbols (σx, τxy, g, a₁₁), units.
- Maths: next. Plots: after.
