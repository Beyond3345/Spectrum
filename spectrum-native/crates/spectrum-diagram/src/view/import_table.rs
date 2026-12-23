//! Import table… (DC43): the tables in the project's documents, offered as plot series.
//!
//! The scanner reads the documents beside the diagram (.tex, .ltx, .typ, .md, .csv, .tsv,
//! skipping hidden folders and build output) and the editor's open document, which comes first
//! and as it is there, unsaved changes and all. The sheet lists each table with its caption and
//! size, then its x column and the y columns to import go through `ImportedTable::import_into`
//! into the open plot.

use std::collections::HashSet;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString,
    Stateful, Styled, Window, div, prelude::*, px,
};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, editor_font_family};
use spectrum_ui::i18n::diagram::Key;
use spectrum_ui::{
    PillButton, SpectrumIcon, choice_menu, field_box, icon, sheet, sheet_actions, toggle,
};

use super::ComposerView;
use super::widgets::{alpha, tag};
use crate::format::drawn_text;
use crate::i18n::{t, tf};
use crate::session::Session;
use crate::studio::{CodeContext, StudioId};
use crate::studios::plots::form;
use crate::studios::plots::import::{columns_of, is_semicolon_csv, plain};
use crate::studios::plots::model::PlotModel;
use crate::studios::plots::table_import::{
    ImportedTable, extract_tables_from_document, table_format,
};

/// The documents a project's tables can be in.
const DOCUMENTS: &[&str] = &["tex", "ltx", "typ", "md", "csv", "tsv"];

/// The files a plot can read its data from (2.8's).
const DATA_FILES: &[&str] = &["csv", "tsv", "dat", "txt"];

/// A data file of the project: its path with "/" from the root, and what its first lines say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DataFile {
    pub(crate) path: String,
    pub(crate) columns: Vec<String>,
    /// A .csv split by semicolons, with decimal commas.
    pub(crate) semicolons: bool,
}

/// The project's data files. Only the start of each is read: the columns are named there.
pub(super) fn data_files(root: &Path) -> Vec<DataFile> {
    let read = |path: PathBuf| {
        let mut start = Vec::new();
        let file = std::fs::File::open(&path).ok()?;
        file.take(64 * 1024).read_to_end(&mut start).ok()?;
        let text = String::from_utf8_lossy(&start);
        let path = relative(root, &path);
        Some(DataFile {
            columns: columns_of(&path, &text),
            semicolons: is_semicolon_csv(&path, &text),
            path,
        })
    };
    let files = documents_in(root, DATA_FILES).into_iter();
    files.filter_map(read).collect()
}

/// The biggest data file the canvas reads.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// A data file's whole text, or why the canvas can't draw it. Only a plain file in the project is
/// read, whatever the drawing names.
fn data_text(root: &Path, file: &str) -> Result<String, String> {
    let gone = |()| tf(Key::DataFileGone, &[("file", &file)]);
    let inside = Path::new(file)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if !inside {
        return Err(gone(()));
    }
    let path = root.join(file);
    let about = std::fs::metadata(&path).map_err(|_| gone(()))?;
    if !about.is_file() {
        return Err(gone(()));
    }
    if about.len() > MOST_BYTES {
        return Err(tf(Key::DataFileTooBig, &[("file", &file)]));
    }
    let bytes = std::fs::read(&path).map_err(|_| gone(()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Folders that hold build output or a tool's cache, never a document to import from.
const SKIPPED: [&str; 7] = [
    "target",
    "build",
    "dist",
    "out",
    "node_modules",
    "obj",
    "__pycache__",
];

/// One table found in a project document.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ProjectTable {
    /// The document, as a path with "/" from the project's root.
    pub(super) file: String,
    /// The editor's open document: its tables are the text there, unsaved changes and all.
    pub(super) open: bool,
    pub(super) table: ImportedTable,
}

impl ProjectTable {
    /// Rows and columns, as the sheet lists them.
    fn size(&self) -> (usize, usize) {
        let rows = self.table.rows();
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        (rows.len(), columns)
    }

    /// The float's caption, else the first row (the column names, usually), else "No caption".
    fn caption(&self) -> String {
        let caption = self.table.caption().trim();
        if !caption.is_empty() {
            return caption.to_owned();
        }
        let first: Vec<String> = self.table.rows().first().map_or_else(Vec::new, |row| {
            row.iter()
                .map(|cell| plain(cell))
                .filter(|cell| !cell.trim().is_empty())
                .collect()
        });
        if first.is_empty() {
            t(Key::NoCaption).to_owned()
        } else {
            first.join(", ")
        }
    }

    /// The column names the x menu offers: the header's, or "Column 2" where it has none.
    fn column_labels(&self, header: bool) -> Vec<SharedString> {
        self.table
            .columns(header)
            .into_iter()
            .enumerate()
            .map(|(index, column)| {
                if column.label.trim().is_empty() {
                    SharedString::from(tf(Key::ColumnN, &[("n", &(index + 1))]))
                } else {
                    SharedString::from(column.label)
                }
            })
            .collect()
    }
}

/// Whether a file's extension is one the scanner reads.
fn scanned(path: &Path, extensions: &[&str]) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name.starts_with('.') {
        return false;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|document| document.eq_ignore_ascii_case(extension))
        })
}

fn skipped_folder(name: &str) -> bool {
    name.starts_with('.')
        || SKIPPED
            .iter()
            .any(|skipped| skipped.eq_ignore_ascii_case(name))
}

/// Every document under root the scanner reads, sorted so the list keeps its order.
fn documents_in(root: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut documents = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                if !skipped_folder(&entry.file_name().to_string_lossy()) {
                    folders.push(path);
                }
            } else if kind.is_file() && scanned(&path, extensions) {
                documents.push(path);
            }
        }
    }
    documents.sort();
    documents
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every table in the project's documents, the editor's open document first and as it is there.
///
/// Tables keep the order the documents have them in; a path the open document names is not read
/// from disk again, so its tables appear once. Files that can't be read are left out.
pub(super) fn scan_project_tables(
    root: &Path,
    open_document: Option<(&str, &str)>,
) -> Vec<ProjectTable> {
    let mut tables = Vec::new();
    let mut listed = HashSet::new();
    if let Some((file, text)) = open_document {
        let file = file.replace('\\', "/");
        listed.insert(file.clone());
        if table_format(&file).is_some() {
            tables.extend(tables_of(&file, text, true));
        }
    }
    for path in documents_in(root, DOCUMENTS) {
        let file = relative(root, &path);
        if !listed.insert(file.clone()) {
            continue;
        }
        // a dump that size isn't a table for a figure, and every one of them is read here
        if std::fs::metadata(&path).is_ok_and(|about| about.len() > MOST_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        tables.extend(tables_of(&file, &text, false));
    }
    tables
}

fn tables_of(file: &str, text: &str, open: bool) -> Vec<ProjectTable> {
    extract_tables_from_document(text, file)
        .into_iter()
        .map(|table| ProjectTable {
            file: file.to_owned(),
            open,
            table,
        })
        .collect()
}

/// The Import table… sheet's state: what was found, what's chosen, and how it goes in.
pub(super) struct ImportSheet {
    tables: Vec<ProjectTable>,
    loading: bool,
    chosen: Option<usize>,
    /// The first row names the columns.
    header: bool,
    /// The column the x values come from.
    x: usize,
    /// The columns that become series.
    ys: Vec<usize>,
    /// Why the last import was refused, shown in the sheet.
    error: String,
    /// The panel of a group the table goes in.
    panel: Option<usize>,
}

impl ImportSheet {
    pub(super) fn loading() -> Self {
        Self {
            tables: Vec::new(),
            loading: true,
            chosen: None,
            header: true,
            x: 0,
            ys: Vec::new(),
            error: String::new(),
            // a group's table goes in a panel, never in the plot around them, which isn't drawn
            panel: Some(0),
        }
    }

    /// The scan's tables: the first is chosen, with its header, x and series columns guessed.
    pub(super) fn loaded(&mut self, tables: Vec<ProjectTable>) {
        self.tables = tables;
        self.loading = false;
        self.chosen = None;
        if self.tables.is_empty() {
            self.ys.clear();
        } else {
            self.pick(0);
        }
    }

    /// Chooses a table: its header (when the first row reads as one), x column 0 and every numeric
    /// column after x as a series, as 2.8.1 did.
    fn pick(&mut self, index: usize) {
        let Some(table) = self.tables.get(index) else {
            return;
        };
        let header = table.table.has_header();
        let ys = table.table.series_columns(header);
        self.chosen = Some(index);
        self.header = header;
        self.x = 0;
        self.ys = ys;
        self.error.clear();
    }

    fn chosen_table(&self) -> Option<&ProjectTable> {
        self.chosen.and_then(|index| self.tables.get(index))
    }

    fn set_header(&mut self, header: bool) {
        self.header = header;
    }

    fn set_x(&mut self, x: usize) {
        self.x = x;
        self.ys.retain(|y| *y != x);
    }

    fn toggle_series(&mut self, column: usize) {
        if let Some(at) = self.ys.iter().position(|y| *y == column) {
            self.ys.remove(at);
        } else if column != self.x && column < self.column_labels().len() {
            self.ys.push(column);
            self.ys.sort_unstable();
        }
    }

    fn column_labels(&self) -> Vec<SharedString> {
        self.chosen_table()
            .map_or_else(Vec::new, |table| table.column_labels(self.header))
    }

    /// The x column holds words: its labels become ticks and a single series draws bars.
    fn x_symbolic(&self) -> bool {
        self.chosen_table()
            .is_some_and(|table| table.table.x_is_symbolic(self.header, self.x))
    }

    /// Imports the chosen columns into the session's plot, then commits them as one undo step.
    ///
    /// The plot's code is the truth, so the changed model is written by the studio and read back
    /// through the session rather than reached into: that keeps the canvas, the code and the file
    /// in step exactly as a canvas edit does. A drawing that keeps hand-written lines is refused,
    /// because rewriting its code would drop them.
    fn apply(&self, session: &mut Session) -> Result<(), String> {
        let Some(chosen) = self.chosen_table() else {
            return Err(t(Key::ChooseTable).to_owned());
        };
        if !session.can_draw() {
            return Err(t(Key::PlotWaitsForCode).to_owned());
        }
        if session.raw_lines() > 0 {
            return Err(t(Key::PlotHandLines).to_owned());
        }
        if self.ys.is_empty() {
            return Err(t(Key::ChooseSeries).to_owned());
        }
        let (Some(mut drawing), Some(studio)) =
            (session.drawing().cloned(), session.studio().cloned())
        else {
            return Err(t(Key::PlotNoChangesHere).to_owned());
        };
        let mut model: PlotModel = serde_json::from_value(drawing.model().clone())
            .map_err(|error| tf(Key::PlotDataUnreadable, &[("error", &error)]))?;
        chosen
            .table
            .import_into(
                form::panel_mut(&mut model, self.panel),
                self.header,
                self.x,
                &self.ys,
            )
            .map_err(|error| error.to_string())?;
        drawing.set_model(
            serde_json::to_value(&model)
                .map_err(|error| tf(Key::PlotDataUnwritable, &[("error", &error)]))?,
        );
        // a plot's writer ignores the context: it is the frame's Typst version for other studios
        let code = studio
            .to_code(&drawing, &[], &CodeContext::default())
            .map_err(|error| error.to_string())?;
        // read the code back before the session takes it, so one it can't read never lands there
        studio
            .parse(&code.body, session.language(), Some(&drawing))
            .map_err(|error| error.to_string())?;
        let text = drawn_text(session.language(), &code);
        if text == session.code() {
            return Ok(());
        }
        // anything already on the canvas is its own undo step, not part of the import
        session.commit();
        let was = session.code().to_owned();
        session.type_code(&text);
        if !session.reparse() {
            session.type_code(&was);
            let _ = session.reparse();
            return Err(t(Key::ImportDidntReadBack).to_owned());
        }
        session.commit();
        Ok(())
    }
}

impl ComposerView {
    /// Reads the data files the canvas draws from, off the UI thread, then draws it again: those
    /// not read yet, or `again` all of them, for what another app has written.
    pub(super) fn ask_data(&mut self, again: bool, cx: &mut Context<Self>) {
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let (Some(studio), Some(drawing)) = (editor.session.studio(), editor.session.drawing())
        else {
            return;
        };
        let studio = studio.clone();
        let mut wanted = studio.data_files(drawing);
        wanted.retain(|file| editor.data_read.insert(file.clone()) || again);
        if wanted.is_empty() {
            return;
        }
        let reading = cx.background_spawn(async move {
            let read = |file: String| (data_text(&root, &file), file);
            wanted.into_iter().map(read).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            for (text, file) in reading.await {
                studio.data_file_read(&file, text);
            }
            let _ = this.update(cx, |this, cx| {
                if let Some(editor) = this.editor_mut() {
                    editor.scene = editor.session.scene();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens Import table… for a Plots & Data drawing and looks for the project's tables off the
    /// UI thread.
    pub(super) fn open_import_table(&mut self, cx: &mut Context<Self>) {
        let importable = self.editor().is_some_and(|editor| {
            editor
                .session
                .studio()
                .is_some_and(|studio| studio.id() == StudioId::Plots)
                && editor.session.can_draw()
        });
        if !importable {
            return;
        }
        self.import_scan = self.import_scan.wrapping_add(1);
        let mine = self.import_scan;
        let panel = self.editor().and_then(|editor| {
            let model = editor.session.drawing()?.model().clone();
            let model: PlotModel = serde_json::from_value(model).ok()?;
            form::target(&model, &editor.selection)
        });
        self.import = Some(ImportSheet {
            panel,
            ..ImportSheet::loading()
        });
        let root = self.options.root.clone();
        let open = self.open_document.as_ref().and_then(|ask| ask(cx));
        let scanning = cx.background_spawn(async move {
            let open = open
                .as_ref()
                .map(|(file, text)| (file.as_str(), text.as_str()));
            scan_project_tables(&root, open)
        });
        cx.spawn(async move |this, cx| {
            let tables = scanning.await;
            let _ = this.update(cx, |this, cx| {
                // the sheet was closed or opened again while the scan ran
                if this.import_scan != mine {
                    return;
                }
                if let Some(sheet) = this.import.as_mut() {
                    sheet.loaded(tables);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn close_import_table(&mut self, cx: &mut Context<Self>) {
        self.import = None;
        self.import_scan = self.import_scan.wrapping_add(1);
        cx.notify();
    }

    /// The sheet's Import: the chosen columns become the plot's series, saved and compiled at once.
    pub(super) fn apply_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut sheet) = self.import.take() else {
            return;
        };
        let applied = match self.editor_mut() {
            Some(editor) => sheet.apply(&mut editor.session),
            None => Err(t(Key::PlotClosed).to_owned()),
        };
        match applied {
            Ok(()) => {
                self.import_scan = self.import_scan.wrapping_add(1);
                self.changed(window, cx);
                // a finished action compiles now, rather than after the typing pause
                if let Some(editor) = self.editor_mut() {
                    editor.refresh_task = None;
                }
                self.refresh(window, cx);
            }
            Err(why) => {
                sheet.error = why;
                self.import = Some(sheet);
                cx.notify();
            }
        }
    }

    /// The sheet over the composer, while it is open.
    pub(super) fn import_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet_state = self.import.as_ref()?;
        let session = &self.editor()?.session;
        let hue = theme.toolbar(StudioId::Plots.slot()).text;
        let view = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, ComposerView::close_import_table);
        };
        let body = div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(body_content(sheet_state, theme, hue, session, cx))
            .child(import_actions(sheet_state, session, cx));
        Some(
            sheet(
                "import-table",
                theme,
                560.,
                t(Key::ImportATable),
                dismiss,
                body,
            )
            .into_any_element(),
        )
    }
}

/// The sheet's scrolling body: the tables found, and the chosen one's shape and columns.
fn body_content(
    sheet: &ImportSheet,
    theme: &SpectrumTheme,
    hue: Hsla,
    session: &Session,
    cx: &mut Context<ComposerView>,
) -> Stateful<Div> {
    let mut body = div()
        .id("import-table-body")
        .flex()
        .flex_col()
        .gap(px(10.))
        .px(px(20.))
        .pb(px(12.))
        .max_h(px(440.))
        .overflow_y_scroll();
    if sheet.loading {
        return body.child(
            div()
                .py(px(18.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(t(Key::LookingForTables)),
        );
    }
    if sheet.tables.is_empty() {
        return body
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .child(t(Key::NoTables)),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(t(Key::TablesListed)),
            );
    }
    body = body.child(table_choices(sheet, theme, hue, cx));
    if let Some(chosen) = sheet.chosen_table() {
        body = body
            .child(table_preview(chosen, sheet.header, theme))
            .child(header_row(sheet, cx))
            .child(x_row(sheet, theme, cx))
            .child(series_rows(sheet, theme, hue, cx))
            .child(symbolic_row(sheet, theme))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(t(Key::EachBecomesSeries)),
            );
    }
    if !sheet.error.is_empty() {
        body = body.child(
            div()
                .text_size(px(11.))
                .text_color(theme.red_text())
                .child(sheet.error.clone()),
        );
    }
    if session.raw_lines() > 0 {
        body = body.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.amber_text())
                .child(t(Key::HandLinesFirst)),
        );
    }
    body
}

/// The tables found, each a row: document, caption and size.
fn table_choices(
    sheet: &ImportSheet,
    theme: &SpectrumTheme,
    hue: Hsla,
    cx: &mut Context<ComposerView>,
) -> Div {
    let mut list = div().flex().flex_col().gap(px(4.));
    for (index, table) in sheet.tables.iter().enumerate() {
        let chosen = sheet.chosen == Some(index);
        let (rows, columns) = table.size();
        let mut name = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_w_0()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(div().min_w_0().truncate().child(table.file.clone()));
        if table.open {
            name = name.child(tag(theme, t(Key::OpenTag), false));
        }
        list = list.child(
            div()
                .id(("import-table", index))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(RADIUS_CONTROL))
                .border_1()
                .border_color(if chosen { hue } else { theme.border })
                .bg(if chosen {
                    alpha(hue, 0.08)
                } else {
                    theme.bg_panel
                })
                .cursor_pointer()
                .hover(|style| style.border_color(hue))
                .child(icon(
                    SpectrumIcon::Table,
                    14.,
                    if chosen { hue } else { theme.text_tertiary },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(name)
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .child(table.caption()),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.5))
                        .text_color(theme.text_tertiary)
                        .child(format!(
                            "{} · {}",
                            counted(rows, Key::OneRow, Key::Rows),
                            counted(columns, Key::OneColumn, Key::Columns)
                        )),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(sheet) = this.import.as_mut() {
                        sheet.pick(index);
                    }
                    cx.notify();
                })),
        );
    }
    list
}

fn counted(number: usize, one: Key, many: Key) -> String {
    if number == 1 {
        t(one).to_owned()
    } else {
        tf(many, &[("n", &number)])
    }
}

/// The first rows of the chosen table, as plain text.
fn table_preview(chosen: &ProjectTable, header: bool, theme: &SpectrumTheme) -> Div {
    let rows = chosen.table.rows();
    let mut table = div()
        .flex()
        .flex_col()
        .gap(px(1.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(theme.bg_code_border)
        .bg(theme.bg_code)
        .font_family(editor_font_family())
        .text_size(px(10.5));
    for (index, row) in rows.iter().take(5).enumerate() {
        table = table.child(
            div()
                .flex()
                .gap(px(8.))
                .when(header && index == 0, |row| {
                    row.font_weight(FontWeight::SEMIBOLD)
                })
                .children(row.iter().map(|cell| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(plain(cell))
                        .into_any_element()
                })),
        );
    }
    let mut out = div().flex().flex_col().gap(px(3.)).child(table);
    if rows.len() > 5 {
        out = out.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_tertiary)
                .child(tf(Key::MoreRows, &[("n", &(rows.len() - 5))])),
        );
    }
    out
}

fn header_row(sheet: &ImportSheet, cx: &mut Context<ComposerView>) -> Div {
    let view = cx.entity().downgrade();
    let on = sheet.header;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(div().text_size(px(12.)).child(t(Key::FirstRowNames)))
        .child(toggle(
            "import-header",
            on,
            t(Key::FirstRowNames),
            move |&on, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    if let Some(sheet) = this.import.as_mut() {
                        sheet.set_header(on);
                    }
                    cx.notify();
                });
            },
        ))
}

fn x_row(sheet: &ImportSheet, theme: &SpectrumTheme, cx: &mut Context<ComposerView>) -> Div {
    let view = cx.entity().downgrade();
    let options = sheet.column_labels();
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(t(Key::XFrom)),
        )
        .child(field_box(theme, 280.).child(choice_menu(
            "import-x",
            theme,
            options,
            Some(sheet.x),
            move |index, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    if let Some(sheet) = this.import.as_mut() {
                        sheet.set_x(index);
                    }
                    cx.notify();
                });
            },
        )))
}

/// A checkbox row for each column that can become a series.
fn series_rows(
    sheet: &ImportSheet,
    theme: &SpectrumTheme,
    hue: Hsla,
    cx: &mut Context<ComposerView>,
) -> Div {
    let mut choices = div().flex().flex_wrap().gap(px(5.));
    for (column, label) in sheet.column_labels().iter().enumerate() {
        if column == sheet.x {
            continue;
        }
        let on = sheet.ys.contains(&column);
        choices = choices.child(
            div()
                .id(("import-series", column))
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(RADIUS_CONTROL))
                .border_1()
                .border_color(if on { hue } else { theme.border })
                .bg(if on { alpha(hue, 0.1) } else { theme.bg_panel })
                .text_size(px(11.5))
                .font_weight(if on {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if on { theme.text } else { theme.text_secondary })
                .cursor_pointer()
                .hover(|style| style.border_color(hue))
                .child(
                    div()
                        .flex_none()
                        .size(px(10.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(if on { hue } else { theme.border_strong })
                        .when(on, |box_| box_.bg(hue)),
                )
                .child(label.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(sheet) = this.import.as_mut() {
                        sheet.toggle_series(column);
                    }
                    cx.notify();
                })),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(t(Key::SeriesForEach)),
        )
        .child(choices)
}

/// Whether x is numbers or words: words are plotted at 1, 2, 3 with ticks, and one series as bars.
fn symbolic_row(sheet: &ImportSheet, theme: &SpectrumTheme) -> Div {
    let symbolic = sheet.x_symbolic();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(tag(
            theme,
            if symbolic {
                t(Key::XWords)
            } else {
                t(Key::XNumbers)
            },
            symbolic,
        ))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_secondary)
                .child(if symbolic {
                    t(Key::PlottedAtTicks)
                } else {
                    t(Key::EachRowAtX)
                }),
        )
}

fn import_actions(sheet: &ImportSheet, session: &Session, cx: &mut Context<ComposerView>) -> Div {
    let ready = !sheet.loading
        && sheet.chosen_table().is_some()
        && !sheet.ys.is_empty()
        && session.can_draw()
        && session.raw_lines() == 0;
    let cancel = PillButton::secondary("import-cancel", t(Key::Cancel))
        .on_click(cx.listener(|this, _, _, cx| this.close_import_table(cx)))
        .into_any_element();
    let import = PillButton::primary("import-go", t(Key::Import))
        .disabled(!ready)
        .on_click(cx.listener(|this, _, window, cx| this.apply_import(window, cx)))
        .into_any_element();
    sheet_actions([cancel, import])
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;
    use crate::format::DiagramLanguage;
    use crate::studios::built_in;
    use crate::studios::plots::model::Source;

    const TEX: &str = r"\begin{table}
\caption{Errors}
\begin{tabular}{ll}
Method & RMSE \\
A & 0.4 \\
B & 0.2 \\
\end{tabular}
\end{table}";
    const TYPST: &str = r"#figure(
  table(columns: 2, [t], [v], [0], [1], [1], [2]),
  caption: [Speed],
)";
    const MARKDOWN: &str =
        "| Year | Sales |\n| --- | --- |\n| 2021 | 10 |\n| 2022 | 14 |\n\nTable: Sales by year\n";
    const CSV: &str = "Time,Load\n0,1\n1,2.5\n";
    const TSV: &str = "Category\tValue\nA\t3\nB\t5\n";

    fn project_file(root: &Path, rel: &str, text: &str) {
        let path = rel
            .split('/')
            .fold(root.to_path_buf(), |path, part| path.join(part));
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    fn one_table(file: &str, text: &str) -> ProjectTable {
        let mut tables = extract_tables_from_document(text, file);
        assert_eq!(tables.len(), 1, "{file}");
        ProjectTable {
            file: file.to_owned(),
            open: false,
            table: tables.remove(0),
        }
    }

    fn sheet_with(tables: Vec<ProjectTable>) -> ImportSheet {
        let mut sheet = ImportSheet::loading();
        sheet.loaded(tables);
        sheet
    }

    fn plot_text() -> String {
        let starter = crate::catalogue::starters()
            .iter()
            .find(|starter| starter.id == "plot")
            .unwrap();
        starter.file_text().unwrap().to_owned()
    }

    fn open_plot(text: &str) -> Session {
        Session::open(
            text,
            DiagramLanguage::Tikz,
            &built_in(),
            CodeContext::default(),
        )
    }

    fn plot_session() -> Session {
        open_plot(&plot_text())
    }

    fn plot_model(session: &Session) -> PlotModel {
        serde_json::from_value(session.drawing().unwrap().model().clone()).unwrap()
    }

    #[test]
    fn scanning_lists_the_open_document_first_and_skips_hidden_and_build_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        project_file(root, "figures/errors.tex", TEX);
        project_file(root, "figures/notes.ltx", TEX);
        project_file(root, "notes/speed.typ", TYPST);
        project_file(root, "README.md", MARKDOWN);
        project_file(root, "data/load.csv", CSV);
        project_file(root, "data/load.tsv", TSV);
        project_file(root, "src/main.rs", "fn main() {}");
        project_file(root, ".git/old.tex", TEX);
        project_file(root, ".hidden.md", MARKDOWN);
        project_file(root, "target/build/report.tex", TEX);
        project_file(root, "node_modules/pkg/table.md", MARKDOWN);
        project_file(
            root,
            "drafts/open.md",
            "| Old | Value |\n| --- | --- |\n| 0 | 0 |\n",
        );
        let open = "| Year | Sales |\n| --- | --- |\n| 2021 | 10 |\n";
        let found = scan_project_tables(root, Some(("drafts/open.md", open)));
        assert_eq!(found[0].file, "drafts/open.md");
        assert!(found[0].open);
        assert_eq!(found[0].table.rows()[1][1], "10");
        assert_eq!(
            found
                .iter()
                .filter(|table| table.file == "drafts/open.md")
                .count(),
            1,
            "the open document is not read from disk again"
        );
        assert!(
            !found.iter().any(|table| table.table.rows()[0][0] == "Old"),
            "the buffer's text wins over the disk's"
        );

        let files: Vec<&str> = found.iter().map(|table| table.file.as_str()).collect();
        for expected in [
            "figures/errors.tex",
            "figures/notes.ltx",
            "notes/speed.typ",
            "README.md",
            "data/load.csv",
            "data/load.tsv",
        ] {
            assert!(files.contains(&expected), "{expected} in {files:?}");
        }
        for skipped in [
            ".git/old.tex",
            ".hidden.md",
            "target/build/report.tex",
            "node_modules/pkg/table.md",
            "src/main.rs",
        ] {
            assert!(!files.contains(&skipped), "{skipped} in {files:?}");
        }

        let caption = |file: &str| {
            found
                .iter()
                .find(|table| table.file == file)
                .map(|table| table.table.caption().to_owned())
                .unwrap()
        };
        assert_eq!(caption("figures/errors.tex"), "Errors");
        assert_eq!(caption("notes/speed.typ"), "Speed");
        assert_eq!(caption("README.md"), "Sales by year");
    }

    #[test]
    fn a_chosen_table_defaults_its_header_x_and_series_columns() {
        let mut sheet = sheet_with(vec![
            one_table("data/load.csv", CSV),
            one_table("data/words.tsv", TSV),
        ]);
        assert_eq!(sheet.chosen, Some(0));
        assert!(sheet.header);
        assert_eq!(sheet.x, 0);
        assert_eq!(sheet.ys, [1]);
        assert!(!sheet.x_symbolic());

        sheet.pick(1);
        assert_eq!(sheet.chosen, Some(1));
        assert_eq!(sheet.ys, [1]);
        assert!(sheet.x_symbolic());
        let labels: Vec<String> = sheet
            .column_labels()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(labels, ["Category", "Value"]);

        sheet.set_x(1);
        assert_eq!(sheet.x, 1);
        assert_eq!(sheet.ys.len(), 0, "x is not a series too");
        sheet.set_x(0);
        sheet.toggle_series(1);
        assert_eq!(sheet.ys, [1]);
        sheet.toggle_series(1);
        assert_eq!(sheet.ys.len(), 0);
    }

    #[test]
    fn importing_a_table_rewrites_the_plot_code_and_undoes() {
        let mut session = plot_session();
        assert!(session.can_draw());
        let was = session.code().to_owned();
        assert_eq!(plot_model(&session).series.len(), 1);

        let sheet = sheet_with(vec![one_table("sales.md", MARKDOWN)]);
        assert!(sheet.header);
        assert_eq!(sheet.ys, [1]);
        sheet.apply(&mut session).unwrap();

        let code = session.code().to_owned();
        assert!(code.contains("xlabel={Year}"), "{code}");
        assert!(code.contains("ylabel={Sales}"), "{code}");
        assert!(code.contains("coordinates {(2021,10) (2022,14)}"), "{code}");
        assert!(!session.edited_by_hand(), "{code}");
        assert!(session.is_changed());
        assert!(session.can_undo());
        assert!(session.file_text().contains("spectrum-diagram v1"));

        // the untouched placeholder curve gives way to the table, as 2.8.1's blank series did
        let model = plot_model(&session);
        assert_eq!(model.series.len(), 1, "{code}");
        assert_eq!(model.series[0].source, Source::Points);
        assert_eq!(model.series[0].points, "2021, 10\n2022, 14");
        assert!(!code.contains("x^2"), "{code}");

        assert!(session.undo());
        assert_eq!(session.code(), was);
        let undone = plot_model(&session);
        assert_eq!(undone.series.len(), 1);
        assert_eq!(undone.series[0].source, Source::Function);
    }

    #[test]
    fn a_worded_x_imports_as_ticks_and_bars() {
        let mut session = plot_session();
        let sheet = sheet_with(vec![one_table("data/words.tsv", TSV)]);
        assert!(sheet.x_symbolic());
        assert_eq!(sheet.ys, [1]);
        sheet.apply(&mut session).unwrap();

        let code = session.code().to_owned();
        assert!(code.contains("ybar"), "{code}");
        assert!(code.contains("xtick={1,2}"), "{code}");
        assert!(code.contains("xticklabels={{A},{B}}"), "{code}");
        assert!(code.contains("coordinates {(1,3) (2,5)}"), "{code}");

        let model = plot_model(&session);
        assert_eq!(model.xticks, "1 = A; 2 = B");
        assert_eq!(model.xlabel, "Category");
        assert!(model.series.last().unwrap().bars);
    }

    #[test]
    fn a_plot_with_hand_written_lines_is_not_imported_over() {
        let text = plot_text().replace("\\end{axis}", "% keep me\n\\end{axis}");
        let mut session = open_plot(&text);
        assert!(session.raw_lines() > 0);
        let was = session.code().to_owned();
        let sheet = sheet_with(vec![one_table("sales.md", MARKDOWN)]);
        let refused = sheet.apply(&mut session).unwrap_err();
        assert!(refused.contains("hand-written"), "{refused}");
        assert_eq!(session.code(), was);
    }

    /// B-327: the plot around a group's panels isn't drawn.
    #[test]
    fn a_groups_table_goes_in_the_selected_panel() {
        let mut group = open_plot(&plot_text()).drawing().unwrap().clone();
        let one = group.model().clone();
        let mut around = one.clone();
        around["panels"] = serde_json::json!([one, one]);
        group.set_model(around);
        let mut session = open_plot(&crate::format::diagram_file_text(&group, "", None));
        let model = |session: &Session| -> PlotModel {
            serde_json::from_value(session.drawing().unwrap().model().clone()).unwrap()
        };
        let before = model(&session);
        let sheet = ImportSheet {
            panel: Some(1),
            ..sheet_with(vec![one_table("sales.md", MARKDOWN)])
        };
        sheet.apply(&mut session).unwrap();
        let after = model(&session);
        assert_eq!(after.panels[0], before.panels[0]);
        assert_eq!(
            after.panels[1].series.last().unwrap().source,
            Source::Points
        );
        assert_eq!(after.series, before.series);
    }
}
