use super::*;
use crate::AppPaths;
use crate::template::files::copy_dir;
use crate::template::users_entry;

const PAST: &str = "2020-01-01T00:00:00.000Z";

/// One computer: its data folder (with the settings repository's folder) and templates, over a shipped
/// set with one template, `doc`.
struct Computer {
    _tmp: tempfile::TempDir,
    t: Templates,
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn computer() -> Computer {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let seed = base.join("seed");
    put(&seed, "doc/main.tex", "shipped");
    let manifest = json!({
        "templates": [{ "id": "doc", "label": "Document", "mainFile": "main.tex", "category": "reports",
                        "author": "Spectrum" }],
        "categories": [{ "id": "all", "label": "All" }, { "id": "reports", "label": "Reports" }]
    });
    fs::write(seed.join("manifest.json"), manifest.to_string()).unwrap();
    let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
    fs::create_dir_all(paths.data_dir.join("settings-repo")).unwrap();
    let t = Templates::new(&paths, &seed);
    t.seed().unwrap();
    Computer { _tmp: tmp, t }
}

impl Computer {
    /// A template of the user's own saved here, as Save as template does.
    fn make(&self, id: &str, label: &str, text: &str) {
        put(&self.t.dir.join(id), "main.tex", text);
        self.t
            .put_entry(users_entry(id, label, "main.tex", "reports", ""))
            .unwrap();
        // before any later save or deletion, even one in the same millisecond
        self.stamp_at(id, PAST);
    }

    /// A save in the app: new files, the entry stamped at `at`.
    fn save(&self, id: &str, text: &str, at: &str) {
        put(&self.t.dir.join(id), "main.tex", text);
        let entry = self.t.find(id).unwrap();
        self.t.put_entry(entry).unwrap();
        self.stamp_at(id, at);
    }

    fn stamp_at(&self, id: &str, at: &str) {
        let mut fields = Entry::new();
        fields.insert("updatedAt".into(), Value::from(at));
        self.t.stamp(id, &fields).unwrap();
    }

    fn sync(&self, name: &str) {
        self.t.sync_shared(name).unwrap();
    }

    fn entry(&self, id: &str) -> Option<Entry> {
        self.t.find(id).ok()
    }

    fn text(&self, id: &str) -> String {
        fs::read_to_string(self.t.dir.join(id).join("main.tex")).unwrap_or_default()
    }

    fn shared(&self, id: &str) -> Option<Entry> {
        json::read_object(&self.t.shared.join(id).join("template.json"))
            .ok()
            .flatten()
    }

    /// Git's part: this computer's repository folder becomes `from`'s.
    fn pull(&self, from: &Self) {
        let _ = fs::remove_dir_all(&self.t.shared);
        copy_dir(&from.t.shared, &self.t.shared).unwrap();
    }
}

#[test]
fn a_new_template_here_goes_to_the_repository() {
    let a = computer();
    a.make("lab", "Lab", "a");
    a.sync("A");
    let shared = a.shared("lab").unwrap();
    let mine = a.entry("lab").unwrap();
    assert_eq!(str_of(&shared, "origin").len(), 36, "a UUID");
    assert_eq!(str_of(&shared, "origin"), str_of(&mine, "origin"));
    assert_eq!(shared.get("files"), mine.get("files"));
    assert_eq!(
        fs::read_to_string(a.t.shared.join("lab/files/main.tex")).unwrap(),
        "a"
    );
    // a shipped template nobody edited stays out
    assert!(a.shared("doc").is_none());
}

#[test]
fn a_new_template_there_comes_in() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "a");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("lab"), "a");
    let (theirs, mine) = (a.entry("lab").unwrap(), b.entry("lab").unwrap());
    assert_eq!(str_of(&mine, "origin"), str_of(&theirs, "origin"));
    assert_eq!(str_of(&mine, "author"), USER);
    // and nothing changes on the next sync, either side
    b.sync("B");
    assert_eq!(b.shared("lab"), a.shared("lab"));
}

#[test]
fn changed_on_both_the_newer_save_wins() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "a");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    // saved on A, then later on B: B's is the one
    a.save("lab", "from A", "2030-01-01T00:00:00.000Z");
    b.save("lab", "from B", "2030-01-02T00:00:00.000Z");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("lab"), "from B");
    assert_eq!(
        fs::read_to_string(b.t.shared.join("lab/files/main.tex")).unwrap(),
        "from B"
    );
    a.pull(&b);
    a.sync("A");
    assert_eq!(a.text("lab"), "from B");
    // and the other way round: the older save here gives way
    a.save("lab", "newer on A", "2030-02-02T00:00:00.000Z");
    b.save("lab", "older on B", "2030-02-01T00:00:00.000Z");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("lab"), "newer on A");
}

#[test]
fn changed_outside_on_both_moves_this_computers_aside() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "a");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    a.save("lab", "from A", "2030-01-02T00:00:00.000Z");
    a.sync("A");
    // changed by hand on B (its entry's files no longer match), older than A's save
    put(&b.t.dir.join("lab"), "main.tex", "by hand on B");
    b.stamp_at("lab", "2030-01-01T00:00:00.000Z");
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("lab"), "from A");
    let aside = b.entry("lab-b").unwrap();
    assert_eq!(str_of(&aside, "label"), "Lab (B)");
    assert_eq!(b.text("lab-b"), "by hand on B");
}

#[test]
fn deleted_there_goes_here() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "a");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    a.t.delete("lab").unwrap();
    let tomb = a.shared("lab").unwrap();
    assert_eq!(tomb.get("deleted"), Some(&Value::Bool(true)));
    assert_eq!(
        str_of(&tomb, "origin"),
        str_of(&b.entry("lab").unwrap(), "origin")
    );
    assert!(!a.t.shared.join("lab/files").exists());
    b.pull(&a);
    b.sync("B");
    assert!(b.entry("lab").is_none());
    assert!(!b.t.dir.join("lab").exists());
}

#[test]
fn a_built_in_edited_there_comes_in_and_restoring_it_follows() {
    let (a, b) = (computer(), computer());
    put(&a.t.dir.join("doc"), "main.tex", "edited on A");
    let mut entry = a.t.find("doc").unwrap();
    entry.insert("edited".into(), Value::Bool(true));
    a.t.put_entry(entry).unwrap();
    a.stamp_at("doc", PAST);
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("doc"), "edited on A");
    assert_eq!(
        b.entry("doc").unwrap().get("edited"),
        Some(&Value::Bool(true))
    );
    a.t.restore("doc").unwrap();
    b.pull(&a);
    b.sync("B");
    assert_eq!(b.text("doc"), "shipped");
    assert!(b.entry("doc").unwrap().get("edited").is_none());
}

#[test]
fn one_id_made_apart_keeps_both() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "A's lab");
    b.make("lab", "Lab", "B's lab");
    a.sync("A");
    b.pull(&a);
    b.sync("Studio Mac");
    assert_eq!(b.text("lab"), "A's lab");
    let aside = b.entry("lab-studio-mac").unwrap();
    assert_eq!(str_of(&aside, "label"), "Lab (Studio Mac)");
    assert_eq!(str_of(&aside, "author"), USER);
    assert_eq!(b.text("lab-studio-mac"), "B's lab");
    let a_origin = str_of(&a.entry("lab").unwrap(), "origin").to_owned();
    assert_ne!(str_of(&aside, "origin"), a_origin);
    // shared under its own id, so A gets it too
    let shared = b.shared("lab-studio-mac").unwrap();
    assert_eq!(str_of(&shared, "origin"), str_of(&aside, "origin"));
    a.pull(&b);
    a.sync("A");
    assert_eq!(a.text("lab-studio-mac"), "B's lab");
    assert_eq!(a.text("lab"), "A's lab");
}

#[test]
fn the_same_files_made_apart_become_one_template() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "same");
    b.make("lab", "Lab", "same");
    a.sync("A");
    b.pull(&a);
    b.sync("B");
    assert!(b.entry("lab-b").is_none());
    assert_eq!(
        str_of(&b.entry("lab").unwrap(), "origin"),
        str_of(&a.entry("lab").unwrap(), "origin")
    );
}

#[test]
fn files_still_syncing_are_refused_until_they_are_all_there() {
    let (a, b) = (computer(), computer());
    a.make("lab", "Lab", "a");
    a.sync("A");
    b.pull(&a);
    let file = b.t.shared.join("lab/files/main.tex");
    fs::write(&file, "half").unwrap();
    b.sync("B");
    assert!(b.entry("lab").is_none());
    assert!(!b.t.dir.join("lab").exists());
    fs::write(&file, "a").unwrap();
    b.sync("B");
    assert_eq!(b.text("lab"), "a");
}

#[test]
fn a_path_out_of_the_template_is_refused() {
    let dest = tempfile::tempdir().unwrap();
    let src = dest.path().join("src");
    put(&src, "x", "x");
    let hashes = Hashes::from([("../x".to_owned(), random::hex(&Sha1::digest(b"x")))]);
    assert!(copy_shared_files(&src.join("a"), &hashes, &dest.path().join("d")).is_err());
    assert!(copy_shared_files(&src, &Hashes::new(), &dest.path().join("d")).is_err());
}
