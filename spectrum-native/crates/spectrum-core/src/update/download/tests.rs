use std::collections::HashMap;

use super::*;
use crate::update::serve::{run, serve};

const NAME: &str = "Spectrum_3.1.0_aarch64.app.tar.gz";

fn body() -> Vec<u8> {
    (0..200_000u32).map(|i| (i % 251) as u8).collect()
}

fn asset_for(base: &str, body: &[u8]) -> Asset {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    fs::write(tmp.path(), body).unwrap();
    Asset {
        url: format!("{base}/download/{NAME}"),
        sha256: sha256_file(tmp.path()).unwrap(),
        size: body.len() as u64,
    }
}

fn version() -> Version {
    Version::parse("3.1.0").unwrap()
}

#[test]
fn a_download_streams_verifies_and_takes_its_own_name() {
    let body = body();
    let (base, _) = serve(
        HashMap::from([(format!("/download/{NAME}"), body.clone())]),
        true,
    );
    let asset = asset_for(&base, &body);
    let dir = tempfile::tempdir().unwrap();
    let mut seen = Vec::new();
    let file = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |a, b| {
            seen.push((a, b));
        },
    ))
    .unwrap();
    assert_eq!(file, dir.path().join(NAME));
    assert_eq!(fs::read(&file).unwrap(), body);
    assert!(!dir.path().join("staging-3.1.0.part").exists());
    assert_eq!(seen.last(), Some(&(asset.size, asset.size)));
    assert!(
        seen.windows(2).all(|w| w[0].0 <= w[1].0),
        "progress only grows"
    );
    // a second ask finds the verified file without the network
    let again = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(again.unwrap(), file);
}

#[test]
fn a_mismatch_deletes_the_download() {
    let body = body();
    let (base, _) = serve(
        HashMap::from([(format!("/download/{NAME}"), body.clone())]),
        true,
    );
    let mut asset = asset_for(&base, &body);
    asset.sha256 = "0".repeat(64);
    let dir = tempfile::tempdir().unwrap();
    let out = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(out, Err(DownloadError::Mismatch));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "nothing kept");

    // more bytes than the manifest said
    let mut short = asset_for(&base, &body);
    short.size -= 10;
    let out = run(download(
        &short,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(out, Err(DownloadError::TooLarge));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_stopped_download_resumes_with_a_range() {
    let body = body();
    let (base, heads) = serve(
        HashMap::from([(format!("/download/{NAME}"), body.clone())]),
        true,
    );
    let asset = asset_for(&base, &body);
    let dir = tempfile::tempdir().unwrap();
    let part = dir.path().join("staging-3.1.0.part");
    // what a paused download left
    fs::write(&part, &body[..70_000]).unwrap();
    let mut first = None;
    let file = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |a, _| {
            first.get_or_insert(a);
        },
    ))
    .unwrap();
    assert_eq!(fs::read(&file).unwrap(), body);
    assert_eq!(first, Some(70_000), "progress starts where it stopped");
    let head = heads.lock().unwrap()[0].to_ascii_lowercase();
    assert!(head.contains("range: bytes=70000-"), "{head}");

    // a server that ignores ranges sends it all again: the part starts over
    let (plain, _) = serve(
        HashMap::from([(format!("/download/{NAME}"), body.clone())]),
        false,
    );
    let asset = asset_for(&plain, &body);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("staging-3.1.0.part"), b"stale bytes").unwrap();
    let file = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(fs::read(file.unwrap()).unwrap(), body);

    // a corrupt part (resumed, then the hash fails) is deleted
    let dir = tempfile::tempdir().unwrap();
    let part = dir.path().join("staging-3.1.0.part");
    fs::write(&part, vec![0xEE; 70_000]).unwrap();
    let asset = asset_for(&base, &body);
    let out = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(out, Err(DownloadError::Mismatch));
    assert!(!part.exists());
}

#[test]
fn a_cancelled_download_keeps_its_part_for_the_next_try() {
    let body = body();
    let (base, _) = serve(
        HashMap::from([(format!("/download/{NAME}"), body.clone())]),
        true,
    );
    let asset = asset_for(&base, &body);
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let out = run(download(&asset, &version(), dir.path(), &cancel, |_, _| {}));
    assert_eq!(out, Err(DownloadError::Cancelled));
    assert!(
        !dir.path().join(NAME).exists(),
        "nothing unverified is used"
    );
    let file = run(download(
        &asset,
        &version(),
        dir.path(),
        &CancellationToken::new(),
        |_, _| {},
    ));
    assert_eq!(fs::read(file.unwrap()).unwrap(), body);
}

#[test]
fn names_come_from_plain_urls_only() {
    let v = version();
    assert_eq!(
        file_name("https://github.com/x/Spectrum_3.1.0_x64-setup.exe?a=1", &v),
        "Spectrum_3.1.0_x64-setup.exe"
    );
    assert_eq!(file_name("https://github.com/x/..", &v), "update-3.1.0");
    assert_eq!(file_name("https://github.com/x/a%2F..", &v), "update-3.1.0");
    assert_eq!(file_name("https://github.com/x/", &v), "update-3.1.0");
}

#[test]
fn old_staging_files_are_swept() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("staging-3.0.1.part");
    let new = dir.path().join("staging-3.1.0.part");
    fs::write(&old, b"x").unwrap();
    fs::write(&new, b"x").unwrap();
    let day_ago = SystemTime::now() - STALE - Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(day_ago)
        .unwrap();
    sweep(dir.path());
    assert!(!old.exists());
    assert!(new.exists());
}
