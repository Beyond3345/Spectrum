## Unified Code Standard (The Spectrum Rust & GPUI Bible)

To keep the entire codebase uniform across dozens of sessions—especially when built by an AI agent like Opus 5.5—every file
in the repository must strictly obey the following rules. Place a condensed copy of this section into the repo root as `CODING_STANDARD.md`
and reference it in every prompt.

1. Module & Visibility Discipline

- Use modern Rust 2018+ module layout: `foo.rs` + `foo/bar.rs`. **Never** create `mod.rs` files.

- Default to private items; use `pub(crate)` for intra-crate sharing and `pub` only for a crate's documented public API re-exported in `lib.rs`.

- Target **<500 lines per file** (hard cap 800). Split large views into `view.rs` (render), `state.rs` (model), and `actions.rs` (commands).

- No circular crate dependencies. Pure domain crates must **never** appear in `[dependencies]` with `gpui`.

- **GPUI Kit Facade Rule:** Only `spectrum-ui` (and `spectrum-theme`'s sync adapter) may import GPUI Kit directly. Feature crates import Spectrum-themed widgets from `spectrum-ui` so raw kit defaults never leak into the UI and kit upgrades only touch one crate.

2. Naming Conventions

- **GPUI Views:** Suffix with `View` or `Panel` (e.g. `EditorView`, `PdfPanel`, `ResearchPanel`).

- **GPUI Non-Visual Models:** Plain noun (e.g. `ProjectStore`, `CompileManager`).

- **GPUI Events:** Suffix with `Event` (e.g. `EditorEvent::Saved`, `CompileEvent::Finished`).

- **GPUI Actions:** Verb-Noun PascalCase (`CompileProject`, `ToggleSidebar`, `JumpToPdf`).

- **Constructors:** `Foo::new(...)`; async factories: `Foo::load(...)`.

### 3. Mandatory GPUI Entity, Async & Focus Pattern

Every interactive view in `spectrum-*` must follow this exact canonical skeleton:

```
use gpui::{
    actions, div, prelude::*, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Subscription, Window,
};
use spectrum_theme::{AreaHue, SpectrumTheme};

actions!(compile, [CompileDocument, StopCompile]);

pub enum CompilePanelEvent {
    JumpToDiagnostic { path: std::path::PathBuf, line: u32 },
}

pub struct CompilePanel {
    focus_handle: FocusHandle,
    /// ALWAYS store subscriptions so they drop cleanly with the view.
    _subscriptions: Vec<Subscription>,
    status: CompileStatus,
}

impl CompilePanel {
    pub fn new(
        project: Entity<ProjectStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let sub = cx.subscribe_in(&project, window, Self::on_project_event);
        Self {
            focus_handle,
            _subscriptions: vec![sub],
            status: CompileStatus::Idle,
        }
    }

    fn on_compile(&mut self, _: &CompileDocument, _window: &mut Window, cx: &mut Context<Self>) {
        // NEVER block the foreground thread. Spawn async work and update via WeakEntity.
        cx.spawn(async move |this, cx| {
            let result = crate::runtime::spawn_tokio(run_compile_job()).await;
            let _ = this.update(cx, |panel, cx| {
                panel.status = CompileStatus::from_result(result);
                cx.notify();
            });
        })
        .detach();
    }
}

impl EventEmitter<CompilePanelEvent> for CompilePanel {}

impl Focusable for CompilePanel {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CompilePanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        let area = theme.area(AreaHue::Writing);

        div()
            .id("compile-panel")
            .track_focus(&self.focus_handle)
            .key_context("CompilePanel")
            .on_action(cx.listener(Self::on_compile))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .text_color(area.text)
            .child("...")
    }
}
```

### 4. Error Handling, Logging & Theme Rules

Error Handling

- Library crates define typed enums with `thiserror::Error`.

- `anyhow` is allowed **only** in `spectrum-app` binary/CLI glue and tests.

- **Zero** `.unwrap()` or `.expect()` in production code (enforced via Clippy lints).

- Every user-visible error maps to `UserNotice { title, detail, action }` for Toasts/Banners.

Theme & Styling

- **Zero hardcoded hex colours** outside `spectrum-theme`.

- Always read colours via `cx.global::<SpectrumTheme>()` and `theme.area(AreaHue::...)`.

- Use a 4px spacing scale (`px(4.)`, `px(8.)`, `px(12.)`, `px(16.)`, `px(24.)`).

- Never rely on colour alone: pair icons, labels, or selection states for accessibility.

Observability & Tests

- Use `tracing` (`info!`, `warn!`, `error!`, `#[instrument]`); zero `println!`.

- Write logs to rotating file in OS log dir (matching `~/Library/Logs/com.beyond3345.spectrum/`).

- Every pure-Rust crate must have unit tests; every bug fix adds a regression test first.

### 5. Workspace Lints & Formatting Config

Enforce the standard mechanically in root `Cargo.toml` so CI rejects drift automatically:

```
[workspace.lints.rust]
unsafe_code = "deny"                # Override with #[allow(unsafe_code)] ONLY in FFI modules (Hunspell/PDFium/macOS)
unused_must_use = "deny"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
dbg_macro = "deny"
todo = "warn"
print_stdout = "deny"
module_name_repetitions = "allow"
must_use_candidate = "allow"
missing_errors_doc = "allow"
```

Section 07
