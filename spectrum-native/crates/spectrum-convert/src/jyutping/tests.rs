//! 2.8.1's `test/jyutping.test.js` (every case; the routes' HTTP parts as the check functions) and the editor's
//! `jyutping.check.ts`, plus the filesystem side that 2.8 covered only in real compiles.

mod editor;
mod files;

use serde_json::json;

use super::*;

const DOC: &str = "\\documentclass{article}\n% \\usepackage{xeCJK}\n\\usepackage{amsmath}\n\\begin{document}\n銀行\n\\setCJKmainfont{Body Font}\n\\end{document}\n";

fn opts(value: serde_json::Value) -> JyutpingOptions {
    serde_json::from_value(value).unwrap()
}

fn pre(text: &str, options: serde_json::Value, font: &str, engine: JyutpingEngine) -> String {
    jyutping_preamble(text, &opts(options), font, engine, false).unwrap()
}

fn preamble_of(text: &str) -> &str {
    text.split("\\begin{document}").next().unwrap()
}

fn has_line(text: &str, line: &str) -> bool {
    text.split('\n').any(|l| l == line)
}

#[test]
fn the_preamble_gets_xecjk_one_font_line_and_xjyutping_once() {
    let text = pre(
        DOC,
        json!({ "fancy": true }),
        "bundled:noto-serif-tc",
        JyutpingEngine::Auto,
    );
    assert_eq!(
        preamble_of(&text),
        "\\documentclass{article}\n% \\usepackage{xeCJK}\n\\usepackage{amsmath}\n\\usepackage{xeCJK}\n\\setCJKmainfont{NotoSerifTC-Regular.otf}[BoldFont=NotoSerifTC-Bold.otf]\n\\usepackage[fancy]{xjyutping}\n"
    );
    // the body is as it was, its own \setCJKmainfont too
    assert_eq!(
        text.split("\\begin{document}").nth(1),
        DOC.split("\\begin{document}").nth(1)
    );
    // twice is once
    assert_eq!(
        pre(
            &text,
            json!({ "fancy": true }),
            "bundled:noto-serif-tc",
            JyutpingEngine::Auto
        ),
        text
    );
}

#[test]
fn a_new_font_or_new_options_change_their_lines_where_they_are() {
    let first = pre(
        DOC,
        json!({ "fancy": true }),
        "bundled:noto-serif-tc",
        JyutpingEngine::Auto,
    );
    let next = pre(
        &first,
        json!({ "lazy": "all", "script": "simplified" }),
        "Songti TC",
        JyutpingEngine::Auto,
    );
    let lines: Vec<&str> = next.split('\n').collect();
    assert_eq!(lines[4], "\\setCJKmainfont{Songti TC}");
    assert_eq!(
        lines[5],
        "\\usepackage[lazy=all,script=simplified]{xjyutping}"
    );
    assert_eq!(lines.len(), first.split('\n').count());
    assert_eq!(preamble_of(&next).matches("\\setCJKmainfont").count(), 1);
    // all defaults: no brackets
    let plain = pre(
        &next,
        json!({ "fancy": false, "ratio": "0.45" }),
        "",
        JyutpingEngine::Auto,
    );
    assert!(has_line(&plain, "\\usepackage{xjyutping}"));
}

#[test]
fn lualatex_swaps_xecjk_for_luatexja_fontspec_and_the_font_command_with_it_and_back() {
    let xe = pre(
        DOC,
        json!({}),
        "bundled:noto-sans-sc",
        JyutpingEngine::Xelatex,
    );
    let lua = pre(
        &xe,
        json!({}),
        "bundled:noto-sans-sc",
        JyutpingEngine::Lualatex,
    );
    assert!(has_line(&lua, "\\usepackage{luatexja-fontspec}"));
    assert!(has_line(
        &lua,
        "\\setmainjfont{NotoSansSC-Regular.otf}[BoldFont=NotoSansSC-Bold.otf]"
    ));
    let head = preamble_of(&lua);
    assert!(!has_line(head, "\\usepackage{xeCJK}") && !head.contains("setCJKmainfont"));
    assert_eq!(lua.split('\n').count(), xe.split('\n').count());
    assert_eq!(
        pre(
            &lua,
            json!({}),
            "bundled:noto-sans-sc",
            JyutpingEngine::Xelatex
        ),
        xe
    );
    // plain luatexja has no \setmainjfont: it becomes luatexja-fontspec
    let ja = pre(
        "\\documentclass{article}\n\\usepackage{luatexja}\n\\begin{document}\n\\end{document}",
        json!({}),
        "",
        JyutpingEngine::Lualatex,
    );
    assert!(ja.contains("\n\\usepackage{luatexja-fontspec}\n\\setmainjfont"));
}

#[test]
fn ctex_stays_whatever_the_engine_and_duplicate_font_lines_are_collapsed() {
    let doc = "\\documentclass[fontset=none]{ctexart}\n\\setCJKmainfont{A}\n\\setmainjfont{B}\n\\usepackage[ratio=0.5]{xjyutping}\n\\usepackage{xjyutping}\n\\begin{document}\n\\end{document}";
    for engine in [JyutpingEngine::Xelatex, JyutpingEngine::Lualatex] {
        let text = pre(doc, json!({}), "bundled:lxgw-wenkai-tc", engine);
        assert_eq!(
            preamble_of(&text),
            "\\documentclass[fontset=none]{ctexart}\n\\setCJKmainfont{LXGWWenKaiTC-Regular.ttf}\n\\usepackage{xjyutping}\n"
        );
    }
    let pkg = pre(
        "\\documentclass{article}\n\\usepackage[UTF8]{ctex}\n\\begin{document}\n\\end{document}",
        json!({}),
        "",
        JyutpingEngine::Lualatex,
    );
    assert!(pkg.contains("\\usepackage[UTF8]{ctex}\n\\setCJKmainfont{NotoSerifTC-Regular.otf}"));
}

#[test]
fn remove_takes_out_xjyutping_and_setup_and_leaves_the_cjk_lines_and_comments() {
    let on = pre(DOC, json!({ "fancy": true }), "", JyutpingEngine::Auto).replace(
        "\\begin{document}",
        "\\xjyutpingsetup{ratio=0.5}\n% \\usepackage{xjyutping}\n\\begin{document}",
    );
    let off = jyutping_preamble(
        &on,
        &JyutpingOptions::default(),
        "",
        JyutpingEngine::Auto,
        true,
    )
    .unwrap();
    assert!(!off.split('\n').any(
        |l| (l.starts_with("\\usepackage") && l.contains("xjyutping"))
            || l.starts_with("\\xjyutpingsetup")
    ));
    assert!(has_line(&off, "% \\usepackage{xjyutping}"));
    assert!(off.contains("\n\\usepackage{xeCJK}\n\\setCJKmainfont"));
    // in a list with other packages
    let list = jyutping_preamble("\\documentclass{article}\n\\usepackage{amsmath,xjyutping}\n\\begin{document}\n\\end{document}", &JyutpingOptions::default(), "", JyutpingEngine::Auto, true).unwrap();
    assert!(has_line(&list, "\\usepackage{amsmath}"));
}

#[test]
fn the_preamble_keeps_windows_line_ends_and_a_file_without_begin_document_is_refused() {
    let crlf = pre(
        &DOC.replace('\n', "\r\n"),
        json!({}),
        "",
        JyutpingEngine::Auto,
    );
    assert!(
        crlf.match_indices('\n')
            .all(|(i, _)| i > 0 && crlf.as_bytes()[i - 1] == b'\r')
    );
    assert!(matches!(
        jyutping_preamble(
            "\\section{x}",
            &JyutpingOptions::default(),
            "",
            JyutpingEngine::Auto,
            false
        ),
        Err(JyutpingError::NoBeginDocument)
    ));
}

#[test]
fn options_are_written_only_when_not_the_default_and_nothing_that_could_run_tex_gets_in() {
    let all = opts(
        json!({ "ratio": "0.45", "vsep": "1.2em", "hsep": "0.2em plus 0.5em", "width": "1.8em", "format": "\\color{gray}", "multiple": "\\color{red}", "lazy": true, "align": "centre", "linebreak": true, "debug": false }),
    );
    assert_eq!(
        package_options(&all),
        "vsep=1.2em,hsep={0.2em plus 0.5em},width=1.8em,format={\\color{gray}},multiple={\\color{red}},lazy,linebreak,align=centre"
    );
    for bad in [
        json!({ "format": "\\input{secret}" }),
        json!({ "format": "\\immediate\\write18{rm -rf}" }),
        json!({ "format": "}\\input{x}{" }),
        json!({ "format": "\\color{gray" }),
        json!({ "font": "\\directlua{os.exit()}" }),
        json!({ "font": "\\catcode`\\%=12" }),
        json!({ "format": "50%" }),
        json!({ "format": "#1" }),
        json!({ "format": "\\textcolor{{nested}}" }),
        json!({ "format": "\\csname input\\endcsname" }),
        json!({ "format": "^^5cinput" }),
        json!({ "ratio": "1;\\relax" }),
        json!({ "vsep": "1em\\relax" }),
        json!({ "hsep": "1em plus \\maxdimen" }),
        json!({ "width": "wide" }),
        json!({ "lazy": "some" }),
        json!({ "script": "latin" }),
        json!({ "align": "center" }),
        json!({ "fancy": "yes" }),
        json!({ "other": 1 }),
    ] {
        assert!(options_problem(&bad).is_some(), "{bad}");
    }
    assert_eq!(
        options_problem(
            &json!({ "font": "\\small\\sffamily", "format": "\\color[HTML]{888888}", "hsep": "0.1em plus 1fil minus 0.05em", "ratio": ".5" })
        ),
        None
    );
    assert_eq!(
        package_options(&opts(json!({ "format": "\\input{x}" }))),
        ""
    );
}

#[test]
fn the_project_setting_is_mode_options_cjk_font_with_a_font_spectrum_or_the_system_has() {
    assert_eq!(
        jyutping_problem(
            &json!({ "mode": "auto", "options": { "fancy": true }, "cjkFont": "bundled:noto-serif-tc" })
        ),
        None
    );
    assert_eq!(
        jyutping_problem(&json!({ "mode": "manual", "cjkFont": "標楷體" })),
        None
    );
    assert_eq!(jyutping_problem(&json!({ "mode": "off" })), None);
    for bad in [
        json!(null),
        json!([]),
        json!({ "mode": "on" }),
        json!({ "mode": "auto", "extra": 1 }),
        json!({ "mode": "auto", "cjkFont": "bundled:nope" }),
        json!({ "mode": "auto", "cjkFont": "Font}\\input{x" }),
        json!({ "mode": "auto", "options": { "format": "\\write" } }),
    ] {
        assert!(jyutping_problem(&bad).is_some(), "{bad}");
    }
}

#[test]
fn the_setting_reads_and_writes_as_2_8_stores_it() {
    let stored = json!({ "mode": "auto", "options": { "fancy": true, "lazy": "all" }, "cjkFont": "bundled:noto-sans-tc" });
    let setting = JyutpingSetting::from_value(&stored).unwrap();
    assert_eq!(setting.options.lazy, Some(Lazy::All));
    assert_eq!(serde_json::to_value(&setting).unwrap(), stored);
    assert!(JyutpingSetting::from_value(&json!({ "mode": "auto", "cjkFont": "x}" })).is_err());
}

#[test]
fn auto_modes_copy_keeps_every_line_where_it_was_around_what_a_scope_cant_hold() {
    let doc = [
        "\\documentclass{article}",
        "\\begin{document}",
        "銀行 % 一 comment",
        "\\begin{itemize}",
        "\\item \\verb|50%| 行路",
        "\\end{itemize}",
        "",
        "\\begin{verbatim}",
        "\\end{document} { 行",
        "\\end{verbatim} after",
        "Text",
        "",
        "\\input{chapters/one}",
        "See \\url{a%20b} here",
        "\\end{document}",
        "",
    ]
    .join("\n");
    let additions = auto_additions(
        &doc,
        &JyutpingOptions::default(),
        "",
        JyutpingEngine::Xelatex,
        Some(std::path::Path::new("/fonts")),
    );
    let out = jyutping_transform(&doc, Role::Main, &additions);
    let lines: Vec<&str> = out.split('\n').collect();
    assert_eq!(lines.len(), doc.split('\n').count());
    assert_eq!(
        lines[1],
        "\\usepackage{xeCJK}\\setCJKmainfont{NotoSerifTC-Regular.otf}[Path={/fonts/},BoldFont=NotoSerifTC-Bold.otf]\\usepackage{xjyutping}\\begin{document}\\begin{jyutpingscope}"
    );
    assert_eq!(lines[2], "銀行 % 一 comment");
    // the \verb in the list closes the scope before the list, and the verbatim after it
    assert_eq!(lines[3], "\\end{jyutpingscope}\\begin{itemize}");
    assert_eq!(lines[4], "\\item \\verb|50%| 行路");
    assert_eq!(lines[8], "\\end{document} { 行");
    assert_eq!(lines[9], "\\end{verbatim} after");
    assert_eq!(lines[10], "\\begin{jyutpingscope}Text");
    // the blank line before \input is left: the scope closes on the next one
    assert_eq!(lines[11], "");
    assert_eq!(lines[12], "\\end{jyutpingscope}\\input{chapters/one}");
    assert_eq!(lines[13], "See \\url{a%20b} here");
    assert_eq!(
        lines[14],
        "\\begin{jyutpingscope}\\end{jyutpingscope}\\end{document}"
    );
    // every scope opened is closed, never two open
    let mut open = 0;
    for (i, _) in out.match_indices("{jyutpingscope}") {
        open += if out[..i].ends_with("\\begin") { 1 } else { -1 };
        assert!(open == 0 || open == 1);
    }
    assert_eq!(open, 0);
}

#[test]
fn an_included_file_is_wrapped_whole_a_subfile_between_begin_and_end_document() {
    let body = |t: &str| jyutping_transform(t, Role::Body, "");
    assert_eq!(
        body("\\section{行}\n行路 % c\n\n"),
        "\\begin{jyutpingscope}\\section{行}\n行路 \\end{jyutpingscope}% c\n\n"
    );
    // a paragraph's own scope ends on the blank line after it
    assert_eq!(
        body("行\n\n路\n"),
        "\\begin{jyutpingscope}行\n\\end{jyutpingscope}\\begin{jyutpingscope}\n路\\end{jyutpingscope}\n"
    );
    assert_eq!(
        body("\\section{行}\n\\verb|x|\n"),
        "\\begin{jyutpingscope}\\section{行}\n\\end{jyutpingscope}\\verb|x|\n"
    );
    assert_eq!(
        body("行\n\\endinput\nafter"),
        "\\begin{jyutpingscope}行\n\\end{jyutpingscope}\\endinput\nafter"
    );
    let sub = "\\documentclass[../main]{subfiles}\n\\begin{document}\n行\n\\end{document}";
    assert_eq!(
        body(sub),
        "\\documentclass[../main]{subfiles}\n\\begin{document}\\begin{jyutpingscope}\n行\n\\end{jyutpingscope}\\end{document}"
    );
    // a main file without \begin{document} is left alone
    assert_eq!(jyutping_transform("行", Role::Main, ""), "行");
}

#[test]
fn what_auto_mode_looks_at_chinese_outside_comments_xjyutping_in_the_preamble_the_bodys_files() {
    assert!(!has_chinese("Hello % 中文\n"));
    assert!(has_chinese("Hello 中文"));
    assert!(loads_xjyutping(
        "\\usepackage[fancy]{xjyutping}\n\\begin{document}"
    ));
    assert!(!loads_xjyutping(
        "% \\usepackage{xjyutping}\n\\begin{document}"
    ));
    let input = |command: &str, file: &str| BodyInput {
        command: command.to_owned(),
        file: file.to_owned(),
    };
    assert_eq!(
        body_inputs(
            "\\input{preamble}\n\\begin{document}\n\\include{a}\n% \\input{b}\n\\import{dir}{c}\n\\subfile{d.tex}\n"
        ),
        vec![
            input("include", "a"),
            input("import", "dir/c"),
            input("subfile", "d.tex")
        ]
    );
    assert_eq!(
        cjk_kind("\\documentclass{ctexbook}\n\\begin{document}"),
        Some(CjkKind::Ctex)
    );
    assert_eq!(
        cjk_kind("\\usepackage{luatexja-fontspec}\n\\begin{document}"),
        Some(CjkKind::LuatexjaFontspec)
    );
    assert_eq!(
        cjk_kind("\\documentclass{article}\\begin{document}Hi\\end{document}"),
        None
    );
}

#[test]
fn the_log_names_the_projects_files_in_place_of_the_copys_across_79_character_lines() {
    use std::path::Path;
    let copy = Path::new("/tmp/cache/jyutping-abc123");
    let line = format!(
        "(/tmp/cache/jyutping-abc123/chapters/one.tex {})",
        "x".repeat(60)
    );
    let notes = format!("[spectrum] {}", "note ".repeat(20));
    let wrapped = [&line[..79], &line[79..], "Short line", &notes].join("\n");
    let mapped = project_paths(&wrapped, copy, Path::new("/Users/me/My Project"));
    let lines: Vec<&str> = mapped.split('\n').collect();
    assert_eq!(lines[0].len(), 79);
    assert_eq!(
        lines[..2].concat(),
        format!("(/Users/me/My Project/chapters/one.tex {})", "x".repeat(60))
    );
    assert_eq!(lines[2..], wrapped.split('\n').collect::<Vec<_>>()[2..]);
    assert_eq!(
        &project_paths(&wrapped.replace('\n', "\r\n"), copy, Path::new("/p"))
            .split("\r\n")
            .next()
            .unwrap()[..3],
        "(/p"
    );
    // TeX's context line, its start cut off
    assert_eq!(
        project_paths("<*> ...che/jyutping-abc123/main.tex", copy, Path::new("/p")),
        "<*> /p/main.tex"
    );
}

#[test]
fn the_preview_document_escapes_the_text_and_gets_the_preamble() {
    let doc = preview_document(
        "銀行 50% {x} \\input",
        &opts(json!({ "fancy": true })),
        "Songti TC",
        JyutpingEngine::Lualatex,
    )
    .unwrap();
    assert!(has_line(&doc, "銀行 50\\% \\{x\\} \\textbackslash{}input"));
    assert!(doc.contains(
        "\\usepackage{luatexja-fontspec}\n\\setmainjfont{Songti TC}\n\\usepackage[fancy]{xjyutping}"
    ));
}

#[test]
fn the_routes_checks_refuse_unsafe_options_other_engines_and_long_previews() {
    // PATCH settings: a jyutping object is checked
    assert_eq!(
        jyutping_problem(
            &json!({ "mode": "auto", "options": { "fancy": true }, "cjkFont": "bundled:noto-sans-tc" })
        ),
        None
    );
    assert!(
        jyutping_problem(&json!({ "mode": "auto", "options": { "format": "\\input{x}" } }))
            .is_some()
    );
    assert!(jyutping_problem(&json!({ "mode": "auto", "cjkFont": "x}" })).is_some());
    // POST preamble
    assert_eq!(
        preamble_request_problem(DOC, &json!({ "fancy": true }), "", "lualatex"),
        None
    );
    assert!(
        pre(DOC, json!({ "fancy": true }), "", JyutpingEngine::Lualatex).contains("\\setmainjfont")
    );
    assert!(
        preamble_request_problem(DOC, &json!({ "font": "\\write18{x}" }), "", "auto").is_some()
    );
    assert_eq!(
        preamble_request_problem(DOC, &json!({}), "", "pdflatex").as_deref(),
        Some("The engine must be auto, xelatex or lualatex.")
    );
    assert_eq!(
        preamble_request_problem(&"x".repeat(MAX_TEXT + 1), &json!({}), "", "auto").as_deref(),
        Some("Send the document’s text.")
    );
    assert!(request_problem(&json!({}), "x}", "auto").is_some());
    // POST preview
    assert_eq!(
        preview_problem(&"行".repeat(501)).as_deref(),
        Some("The preview takes up to 500 characters.")
    );
    assert_eq!(preview_problem(&"行".repeat(500)), None);
    assert_eq!(
        preview_problem("  \n").as_deref(),
        Some("Type some Chinese to preview.")
    );
}
