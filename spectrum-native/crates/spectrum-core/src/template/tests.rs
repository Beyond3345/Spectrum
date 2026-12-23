use super::*;
use serde_json::json;

fn shipped_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates")
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn read_json(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

/// A data folder (canonical, so registry paths compare) and its `Templates` over `seed`.
fn setup(seed: &Path) -> (tempfile::TempDir, AppPaths, Templates) {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
    let templates = Templates::new(&paths, seed);
    (tmp, paths, templates)
}

/// A small shipped set: a featured LaTeX template and a Typst one.
fn small_seed(dir: &Path) {
    put(
        dir,
        "doc/main.tex",
        "\\documentclass{article}\\begin{document}doc\\end{document}",
    );
    put(dir, "doc/refs.bib", "@book{a,}");
    put(dir, "notes/main.typ", "= Notes");
    let manifest = json!({
        "templates": [
            { "id": "notes", "label": "Notes", "mainFile": "main.typ", "category": "notes",
              "description": "Typst notes", "tags": ["Typst"], "author": "Spectrum", "featured": false },
            { "id": "doc", "label": "Document", "mainFile": "main.tex", "category": "reports",
              "description": "A document", "tags": [], "author": "Spectrum", "featured": true }
        ],
        "categories": [
            { "id": "all", "label": "All" }, { "id": "notes", "label": "Notes" },
            { "id": "reports", "label": "Reports" }, { "id": "cv", "label": "CV" }
        ]
    });
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

// 2.8's templates.test.js: seeding an existing install adds new templates, refreshes shipped entries and
// keeps uploads
#[test]
fn seeding_an_existing_install_keeps_uploads_and_edits() {
    let shipped_dir = shipped_dir();
    let (_tmp, _paths, templates) = setup(&shipped_dir);
    let user_dir = templates.dir().to_path_buf();
    let shipped = read_json(&shipped_dir.join("manifest.json"));
    let shipped_templates = shipped["templates"].as_array().unwrap();
    let acl = shipped_templates
        .iter()
        .find(|t| t["id"] == "acl")
        .unwrap()
        .clone();
    put(&user_dir, "acl/main.tex", "old acl");
    put(&user_dir, "mine/main.tex", "mine");
    put(&user_dir, "cv/cv.tex", "my cv");
    let mine = json!({ "id": "mine", "label": "Mine", "mainFile": "main.tex", "category": "academic",
        "description": "Mine", "tags": [], "author": "User", "featured": false });
    let mut my_cv = mine.clone();
    my_cv["id"] = json!("cv");
    my_cv["label"] = json!("My CV");
    my_cv["mainFile"] = json!("cv.tex");
    let mut letter = shipped_templates
        .iter()
        .find(|t| t["id"] == "letter")
        .unwrap()
        .clone();
    letter["edited"] = json!(true);
    put(&user_dir, "letter/main.tex", "my letter");
    let mut old_acl = acl.clone();
    old_acl["featured"] = json!(true);
    old_acl["descriptionEn"] = json!("old");
    let installed = json!({
        "templates": [old_acl, mine, my_cv, letter],
        "categories": [{ "id": "all", "label": "All" }, { "id": "academic", "label": "Academic" },
            { "id": "resume", "label": "Resume" }]
    });
    fs::write(user_dir.join("manifest.json"), installed.to_string()).unwrap();

    templates.seed().unwrap();
    let manifest = read_json(&user_dir.join("manifest.json"));
    assert_eq!(manifest["categories"], shipped["categories"]);
    let entries = manifest["templates"].as_array().unwrap();
    let entry = |id: &str| entries.iter().find(|t| t["id"] == id).unwrap().clone();
    let mut acl_now = entry("acl");
    let hash = acl_now
        .as_object_mut()
        .unwrap()
        .remove("shippedHash")
        .unwrap();
    assert_eq!(acl_now, acl);
    let hash = hash.as_str().unwrap();
    assert!(hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
    // the app's newer files reach a shipped template the user never edited, not one they did
    assert_eq!(
        fs::read(user_dir.join("acl/main.tex")).unwrap(),
        fs::read(shipped_dir.join("acl/main.tex")).unwrap()
    );
    assert_eq!(entry("letter"), letter);
    assert_eq!(
        fs::read_to_string(user_dir.join("letter/main.tex")).unwrap(),
        "my letter"
    );
    assert_eq!(entry("mine"), mine);
    assert_eq!(entry("cv"), my_cv);
    let mut ids: Vec<&str> = entries.iter().map(|t| t["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let mut expected: Vec<&str> = shipped_templates
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    expected.push("mine");
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(ids, expected);
    assert!(user_dir.join("report-thesis/main.tex").exists());
    let cv: Vec<_> = fs::read_dir(user_dir.join("cv")).unwrap().collect();
    assert_eq!(cv.len(), 1);
    assert_eq!(
        fs::read_to_string(user_dir.join("mine/main.tex")).unwrap(),
        "mine"
    );

    // nothing left to change on the next start
    let before = fs::read(user_dir.join("manifest.json")).unwrap();
    templates.seed().unwrap();
    assert_eq!(fs::read(user_dir.join("manifest.json")).unwrap(), before);

    let list = templates.list();
    let first_plain = list.templates.iter().position(|t| !t.featured).unwrap();
    assert!(first_plain > 0 && list.templates[first_plain..].iter().all(|t| !t.featured));
    assert!(
        list.categories
            .iter()
            .all(|c| c.id == "all" || list.templates.iter().any(|t| t.category == c.id))
    );
    assert!(list.categories.iter().any(|c| c.id == "reports"));
    assert!(
        list.templates
            .iter()
            .find(|t| t.id == "letter")
            .unwrap()
            .edited
    );
    assert!(
        list.templates
            .iter()
            .find(|t| t.id == "mine")
            .unwrap()
            .is_users()
    );

    // 2.8: an unreadable template list is left alone, so edited and own templates aren't lost
    let broken = "\u{feff}{ \"templates\": [ broken";
    fs::write(user_dir.join("manifest.json"), broken).unwrap();
    fs::write(user_dir.join("letter/main.tex"), "my letter, still").unwrap();
    templates.seed().unwrap();
    assert_eq!(
        fs::read_to_string(user_dir.join("manifest.json")).unwrap(),
        broken
    );
    assert_eq!(
        fs::read_to_string(user_dir.join("letter/main.tex")).unwrap(),
        "my letter, still"
    );
    assert!(matches!(
        templates.delete("mine"),
        Err(CoreError::TemplateListUnreadable)
    ));
}

#[test]
fn the_list_puts_featured_first_and_enters_unlisted_folders() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (_tmp, _paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    put(templates.dir(), "loose/paper.tex", "x");
    put(templates.dir(), "empty/readme.txt", "x");
    put(templates.dir(), ".half-done/main.tex", "x");
    let list = templates.list();
    let ids: Vec<&str> = list.templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["doc", "notes", "loose"]);
    let cats: Vec<&str> = list.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(cats, ["all", "notes", "reports"]);
    assert_eq!(list.templates[2].category, "academic");
    assert!(list.templates[1].matches("typst") && !list.templates[1].matches("article"));
    assert!(matches!(
        templates.path("../x"),
        Err(CoreError::BadTemplateName)
    ));
    assert!(matches!(
        templates.path(".x"),
        Err(CoreError::BadTemplateName)
    ));
}

#[test]
fn a_new_project_takes_the_template_without_leftovers() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (_tmp, paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    put(templates.dir(), "doc/main.aux", "leftover");
    put(templates.dir(), "doc/main.pdf", "pdf");
    let (root, meta) = templates
        .new_project("notes", &paths.projects_dir, "My notes")
        .unwrap();
    assert_eq!(meta.main_file.as_deref(), Some("main.typ"));
    assert_eq!(read_meta(&root).unwrap().unwrap(), meta);
    let (root, _) = templates
        .new_project("doc", &paths.projects_dir, "Paper")
        .unwrap();
    assert!(root.join("main.tex").exists() && root.join("refs.bib").exists());
    assert!(!root.join("main.aux").exists() && !root.join("main.pdf").exists());
    assert!(matches!(
        templates.new_project("gone", &paths.projects_dir, "x"),
        Err(CoreError::TemplateNotFound)
    ));
}

#[test]
fn editing_a_built_in_saves_marks_it_edited_and_restores() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (_tmp, paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    let draft = templates.edit("doc").unwrap();
    assert!(!draft.existing);
    assert_eq!(draft.meta.template_draft.as_deref(), Some("doc"));
    assert!(
        draft
            .root
            .starts_with(crate::paths::real_path(&paths.data_dir.join("template-drafts")).unwrap())
    );
    // Continue editing opens the same copy
    let again = templates.edit("doc").unwrap();
    assert!(again.existing && again.root == draft.root);
    // a compile isn't a change; an edit is
    put(&draft.root, "main.log", "compiled");
    templates.close_draft(&draft.root, false).unwrap();
    assert!(!draft.root.exists());
    let draft = templates.edit("doc").unwrap();
    put(&draft.root, "main.tex", "edited");
    assert!(matches!(
        templates.close_draft(&draft.root, false),
        Err(CoreError::UnsavedTemplate)
    ));
    let saved = templates.save_draft(&draft.root).unwrap();
    assert!(saved.edited);
    assert_eq!(
        fs::read_to_string(templates.dir().join("doc/main.tex")).unwrap(),
        "edited"
    );
    assert!(!templates.dir().join("doc/main.log").exists());
    let manifest = read_json(&templates.dir().join("manifest.json"));
    let doc = manifest["templates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "doc")
        .unwrap();
    assert!(doc["updatedAt"].is_string() && doc["files"]["main.tex"].is_string());
    // saved, so Done goes quietly; and seeding leaves the edited template alone
    templates.close_draft(&draft.root, false).unwrap();
    assert_eq!(
        load_registry(&paths.registry_file())
            .unwrap()
            .projects
            .len(),
        0
    );
    templates.seed().unwrap();
    assert_eq!(
        fs::read_to_string(templates.dir().join("doc/main.tex")).unwrap(),
        "edited"
    );
    assert!(matches!(
        templates.delete("doc"),
        Err(CoreError::NotYourTemplate)
    ));
    let restored = templates.restore("doc").unwrap();
    assert!(!restored.edited);
    assert!(
        fs::read_to_string(templates.dir().join("doc/main.tex"))
            .unwrap()
            .contains("doc")
    );
    assert!(templates.close_draft(&paths.data_dir, false).is_err());
}

#[test]
fn save_as_makes_a_template_of_the_users_own_and_delete_removes_it() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (_tmp, paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    let (root, _) = templates
        .new_project("doc", &paths.projects_dir, "Thesis")
        .unwrap();
    put(&root, "main.pdf", "compiled");
    assert!(matches!(
        templates.save_as(&root, "  ", "reports", ""),
        Err(CoreError::TemplateNeedsName)
    ));
    assert!(matches!(
        templates.save_as(&root, "Lab", "all", ""),
        Err(CoreError::TemplateNeedsSection)
    ));
    let saved = templates
        .save_as(&root, "Lab Report Ä", "reports", "  my\n lab   report ")
        .unwrap();
    assert_eq!(saved.id, "lab-report-a");
    assert_eq!(saved.description, "my lab report");
    assert!(saved.is_users());
    assert!(!templates.dir().join("lab-report-a/main.pdf").exists());
    assert_eq!(
        templates
            .save_as(&root, "Lab report a", "reports", "")
            .unwrap()
            .id,
        "lab-report-a-2"
    );
    assert_eq!(
        templates.save_as(&root, "CON", "reports", "").unwrap().id,
        "con-template"
    );
    // a working copy of it, then delete: the template and its copy go
    let draft = templates.edit("lab-report-a").unwrap();
    put(&draft.root, "main.tex", "unsaved");
    templates.delete("lab-report-a").unwrap();
    assert!(!templates.dir().join("lab-report-a").exists() && !draft.root.exists());
    assert!(
        templates
            .list()
            .templates
            .iter()
            .all(|t| t.id != "lab-report-a")
    );
    assert!(matches!(
        templates.restore("con-template"),
        Err(CoreError::NoOriginal { .. })
    ));
}

#[test]
fn save_as_from_a_working_copy_carries_it_on() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (_tmp, paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    let draft = templates.edit("notes").unwrap();
    let saved = templates
        .save_as(&draft.root, "My notes", "notes", "")
        .unwrap();
    // 2.8 left a Typst main file out of a new template
    assert!(templates.dir().join("my-notes/main.typ").exists());
    let meta = read_meta(&draft.root).unwrap().unwrap();
    assert_eq!(meta.template_draft.as_deref(), Some(saved.id.as_str()));
    assert_eq!(meta.name, "My notes");
    let listed = load_registry(&paths.registry_file()).unwrap();
    assert_eq!(listed.projects[0].name, "My notes");
    templates.close_draft(&draft.root, false).unwrap();
}

#[test]
fn uploads_become_the_users_templates() {
    let seed = tempfile::tempdir().unwrap();
    small_seed(seed.path());
    let (tmp, _paths, templates) = setup(seed.path());
    templates.seed().unwrap();
    let zip_path = tmp.path().join("My Paper.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    for (name, text) in [
        (
            "paper/paper.tex",
            "\\documentclass{article}\\begin{document}\\end{document}",
        ),
        ("paper/.git/config", "x"),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        io::Write::write_all(&mut writer, text.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
    let saved = templates.upload(&zip_path).unwrap();
    assert_eq!(
        (saved.id.as_str(), saved.label.as_str()),
        ("my_paper", "My Paper")
    );
    assert_eq!(saved.main_file, "paper.tex");
    assert!(saved.is_users() && saved.category == "academic");
    assert!(!templates.dir().join("my_paper/.git").exists());
    assert!(matches!(
        templates.upload(&zip_path),
        Err(CoreError::TemplateExists)
    ));
    // Chinese names leave nothing for an id: each still gets its own, and only the same name is refused
    for (name, id) in [("论文模板", "template"), ("实验报告", "template-2")] {
        let named = tmp.path().join(format!("{name}.zip"));
        fs::copy(&zip_path, &named).unwrap();
        let saved = templates.upload(&named).unwrap();
        assert_eq!((saved.id.as_str(), saved.label.as_str()), (id, name));
        assert!(matches!(
            templates.upload(&named),
            Err(CoreError::TemplateExists)
        ));
    }
    let bad = tmp.path().join("Bad.zip");
    fs::write(&bad, "not a zip").unwrap();
    assert!(matches!(templates.upload(&bad), Err(CoreError::NotZip)));
    assert!(!templates.dir().join("bad").exists());
}
