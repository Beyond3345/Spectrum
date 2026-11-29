//! The Typst stress document's LaTeX, byte for byte as 2.8.1 wrote it. pandoc's part is canned
//! (`tests/fixtures/convert/golden/stress-typst/*.pandoc.tex`, what pandoc 3.12.1 wrote for the
//! pre-pass's input), so the test runs without tools and holds the rules to 2.8's output
//! (`main.tex`, `chapters/results.tex` beside them, from 2.8.1's `typstToLatex`).

use std::path::Path;

use super::pictures::name_picture;
use super::{finish_project, read_project};
use crate::tex::project_files;
use crate::to_latex::mark_typst_input;

#[test]
fn the_stress_documents_latex_is_2_8s_byte_for_byte() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/convert");
    let root = fixtures.join("stress-typst");
    let golden = fixtures.join("golden/stress-typst");
    let read = |rel: &str| std::fs::read_to_string(golden.join(rel)).unwrap();
    let files = project_files(&root);
    let mut project = read_project(&root, "main.typ", &files).unwrap();
    // each picture as compiling it leaves it
    for i in 0..project.ctx.pictures.len() {
        name_picture(&mut project.ctx, i);
        project.ctx.pictures[i].ok = true;
    }
    for file in &mut project.files {
        // pandoc's input, marked as the service marks it; its output is the canned file
        // (`pandoc --from=typst --to=latex --wrap=preserve --sandbox` on this input)
        mark_typst_input(&file.input, &mut file.state, &mut project.ctx);
        file.latex = read(&file.out.replace(".tex", ".pandoc.tex"));
    }
    let (regions, main) = finish_project(&mut project, "main.typ");
    assert_eq!(main, read("main.tex"));
    assert_eq!(project.files.len(), 2);
    assert_eq!(project.files[1].latex, read("chapters/results.tex"));
    assert_eq!(regions, Vec::new());
}
