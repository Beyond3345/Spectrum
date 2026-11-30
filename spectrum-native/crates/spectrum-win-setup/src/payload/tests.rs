use super::*;

fn fixture(root: &Path) -> PathBuf {
    let source = root.join("source");
    fs::create_dir_all(source.join("assets/empty")).unwrap();
    fs::write(source.join("assets/data.txt"), "Spectrum").unwrap();
    let stub = root.join("stub.exe");
    fs::write(&stub, b"MZ stub").unwrap();
    let exe = root.join("setup.exe");
    pack(&stub, &source, &exe).unwrap();
    exe
}

#[test]
fn round_trip_preserves_paths_and_replaces_files() {
    let root = tempfile::tempdir().unwrap();
    let exe = fixture(root.path());
    let dest = root.path().canonicalize().unwrap().join("installed");
    fs::create_dir_all(dest.join("assets")).unwrap();
    fs::write(dest.join("assets/data.txt"), "old data").unwrap();
    let mut progress = Vec::new();
    let mut payload = open(&exe).unwrap();
    let saved = dest.join("spectrum-setup.exe");
    payload.save_installer(&saved).unwrap();
    assert_eq!(fs::read(&exe).unwrap(), fs::read(saved).unwrap());
    payload
        .extract(&dest, |done, total| progress.push((done, total)))
        .unwrap();
    assert!(dest.join("assets/empty").is_dir());
    assert_eq!(
        fs::read_to_string(dest.join("assets/data.txt")).unwrap(),
        "Spectrum"
    );
    let (done, total) = progress.last().unwrap();
    assert_eq!(done, total);
}

#[test]
fn rejects_corrupt_data_and_magic_at_open() {
    let root = tempfile::tempdir().unwrap();
    let exe = fixture(root.path());
    let mut bytes = fs::read(&exe).unwrap();
    bytes[b"MZ stub".len()] ^= 1;
    fs::write(&exe, &bytes).unwrap();
    assert!(matches!(open(&exe), Err(Error::Checksum)));
    let magic = bytes.len() - 64;
    bytes[magic] ^= 1;
    fs::write(&exe, &bytes).unwrap();
    assert!(matches!(open(&exe), Err(Error::Header)));
}

#[test]
fn rejects_traversal_and_links_in_verified_archive() {
    for (path, kind) in [
        (&b"../escape"[..], tar::EntryType::Regular),
        (b"/escape", tar::EntryType::Regular),
        (b"escape", tar::EntryType::Symlink),
        (b"escape", tar::EntryType::Link),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut header = tar::Header::new_ustar();
        header.as_mut_bytes()[..path.len()].copy_from_slice(path);
        header.set_size(0);
        header.set_entry_type(kind);
        header.set_cksum();
        let mut tar = tar::Builder::new(Vec::new());
        tar.append(&header, &[][..]).unwrap();
        let archive = tar.into_inner().unwrap();
        let compressed = zstd::stream::encode_all(&archive[..], 1).unwrap();
        let mut exe = b"MZ".to_vec();
        exe.extend(&compressed);
        exe.extend(MAGIC);
        exe.extend(2_u64.to_le_bytes());
        exe.extend((compressed.len() as u64).to_le_bytes());
        exe.extend(Sha256::digest(&compressed));
        exe.extend(1_u32.to_le_bytes());
        exe.extend(0_u32.to_le_bytes());
        let path = root.path().join("setup.exe");
        fs::write(&path, exe).unwrap();
        assert!(matches!(
            open(&path).unwrap().extract(
                &root.path().canonicalize().unwrap().join("installed"),
                |_, _| {}
            ),
            Err(Error::Entry(_))
        ));
        assert!(!root.path().join("escape").exists());
    }
}
