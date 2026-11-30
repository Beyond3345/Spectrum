//! Read-only access to 1.10's mirror records. The local project opens normally, and the copy and
//! merge base stay where they were so 1.10 can resume if the user goes back.

use std::path::{Path, PathBuf};

use super::{Registry, is_present, manage::real_or_original, refs::plain_relative};
use crate::CoreError;

/// Reads the location of this project's legacy cloud copy, if its mirror record is valid.
pub fn cloud_folder(data: &Path, id: &str) -> Option<PathBuf> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    let file = data.join("mirror").join(format!("{id}.json"));
    let record = crate::json::read_object(&file).ok()??;
    let location = Path::new(record.get("location")?.as_str()?);
    let rel = Path::new(record.get("rel")?.as_str()?);
    if !location.is_absolute() || (!rel.as_os_str().is_empty() && !plain_relative(rel)) {
        return None;
    }
    Some(real_or_original(&location.join(rel)))
}

/// Refuses to adopt a cloud copy or its descendants while the original remains listed and on disk.
/// Takes the selected folder's canonical path. Uses the 2.8 open-folder notice.
pub fn check_cloud_copy(data: &Path, root: &Path, registry: &Registry) -> Result<(), CoreError> {
    for entry in &registry.projects {
        if let Some(cloud) = cloud_folder(data, &entry.id)
            && root.starts_with(&cloud)
        {
            let local = real_or_original(&entry.path);
            if !local.starts_with(&cloud) && is_present(&local) {
                let name = if entry.name.is_empty() {
                    "a project"
                } else {
                    &entry.name
                };
                return Err(CoreError::refused(
                    "Couldn’t open the folder",
                    format!(
                        "This is the cloud copy of “{name}” that Spectrum 1.10 kept in step with the project on this computer. Open “{name}” from the projects list instead."
                    ),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;
    use crate::project::{ProjectMeta, RegistryEntry, write_meta};

    #[test]
    fn detects_a_live_mirror_without_touching_its_record_or_base() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let local = root.join("local");
        let cloud = root.join("share/paper");
        let child = cloud.join("chapters");
        fs::create_dir_all(&child).unwrap();
        write_meta(&local, &ProjectMeta::default()).unwrap();

        let record = root.join("mirror/paper.json");
        let base = root.join("mirror/paper/base/main.tex");
        let stored = json!({"location": root.join("share"), "rel": "paper", "files": {}});
        crate::json::write_pretty(&record, &stored).unwrap();
        fs::create_dir_all(base.parent().unwrap()).unwrap();
        fs::write(&base, "merge base").unwrap();
        let before = fs::read(&record).unwrap();
        let mut registry = Registry {
            projects: vec![RegistryEntry {
                id: "paper".into(),
                name: "Paper".into(),
                path: local.clone(),
                ..RegistryEntry::default()
            }],
            ..Registry::default()
        };

        assert_eq!(cloud_folder(&root, "paper"), Some(cloud.clone()));
        for folder in [&cloud, &child] {
            assert_eq!(
                check_cloud_copy(&root, folder, &registry)
                    .unwrap_err()
                    .notice()
                    .detail,
                "This is the cloud copy of “Paper” that Spectrum 1.10 kept in step with the project on this computer. Open “Paper” from the projects list instead."
            );
        }
        assert!(check_cloud_copy(&root, &local, &registry).is_ok());
        assert!(check_cloud_copy(&root, &root.join("share/paperwork"), &registry).is_ok());
        registry.projects[0].path = cloud.clone();
        assert!(check_cloud_copy(&root, &cloud, &registry).is_ok());
        registry.projects.clear();
        assert!(check_cloud_copy(&root, &cloud, &registry).is_ok());
        assert_eq!(fs::read(&record).unwrap(), before);
        assert_eq!(fs::read_to_string(&base).unwrap(), "merge base");
    }

    #[test]
    fn ordinary_projects_and_invalid_records_do_not_match() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(cloud_folder(root, "ordinary").is_none());
        assert!(cloud_folder(root, "../ordinary").is_none());
        let file = root.join("mirror/ordinary.json");
        for record in [
            json!({"location": "relative", "rel": "paper"}),
            json!({"location": root, "rel": "../paper"}),
            json!({"location": root, "rel": root}),
        ] {
            crate::json::write_pretty(&file, &record).unwrap();
            assert!(cloud_folder(root, "ordinary").is_none());
        }
    }
}
