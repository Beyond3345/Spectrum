use std::collections::HashMap;

use ed25519_dalek::{Signer as _, SigningKey};

use super::*;
use crate::update::serve::{run, serve};

const MAC: &str = "aarch64-apple-darwin";
const WIN: &str = "x86_64-pc-windows-msvc";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn manifest(version: &str, mac_url: &str) -> Vec<u8> {
    format!(
        r#"{{
  "version": "{version}",
  "publishedAt": "2026-12-01T00:00:00Z",
  "notes": ["Bidirectional Code ↔ Canvas sync", "Citation Standard switcher"],
  "platforms": {{
    "{MAC}": {{ "url": "{mac_url}", "sha256": "{}", "size": 44123456 }},
    "{WIN}": {{
      "url": "https://github.com/Beyond3345/Spectrum/releases/download/v{version}/Spectrum_{version}_x64-setup.exe",
      "sha256": "{}", "size": 41987654
    }}
  }}
}}"#,
        "AB".repeat(32),
        "cd".repeat(32)
    )
    .into_bytes()
}

fn mac_url(version: &str) -> String {
    format!(
        "https://github.com/Beyond3345/Spectrum/releases/download/v{version}/Spectrum_{version}_aarch64.app.tar.gz"
    )
}

fn sign(key: &SigningKey, raw: &[u8]) -> String {
    STANDARD.encode(key.sign(raw).to_bytes())
}

fn trust() -> Trust {
    Trust::test(key(7).verifying_key(), None)
}

#[test]
fn a_signed_manifest_verifies_for_each_platform() {
    let raw = manifest("3.1.0", &mac_url("3.1.0"));
    let sig = sign(&key(7), &raw);
    let mac = verify_with(&raw, &sig, &v("3.0.0"), MAC, &trust()).unwrap();
    assert_eq!(mac.version, v("3.1.0"));
    assert_eq!(mac.notes.len(), 2);
    assert_eq!(mac.published_at.as_deref(), Some("2026-12-01T00:00:00Z"));
    assert_eq!(mac.asset.url, mac_url("3.1.0"));
    assert_eq!(mac.asset.sha256, "ab".repeat(32), "hex is kept lowercase");
    assert_eq!(mac.asset.size, 44_123_456);
    let win = verify_with(&raw, &sig, &v("3.0.0"), WIN, &trust()).unwrap();
    assert!(win.asset.url.ends_with("_x64-setup.exe"));
    assert_eq!(
        verify_with(&raw, &sig, &v("3.0.0"), "x86_64-apple-darwin", &trust()),
        Err(ManifestError::NoAsset)
    );
}

#[test]
fn tampering_and_the_wrong_key_are_refused() {
    let raw = manifest("3.1.0", &mac_url("3.1.0"));
    let sig = sign(&key(7), &raw);
    let current = v("3.0.0");
    // one changed byte, before the JSON is ever read
    let mut changed = raw.clone();
    let at = changed.iter().position(|&b| b == b'1').unwrap();
    changed[at] = b'2';
    assert_eq!(
        verify_with(&changed, &sig, &current, MAC, &trust()),
        Err(ManifestError::BadSignature)
    );
    // a changed signature, a short one, not base64
    let mut bytes = STANDARD.decode(&sig).unwrap();
    bytes[0] ^= 1;
    for bad in [
        STANDARD.encode(&bytes),
        STANDARD.encode([1u8; 32]),
        "!!".into(),
    ] {
        assert_eq!(
            verify_with(&raw, &bad, &current, MAC, &trust()),
            Err(ManifestError::BadSignature)
        );
    }
    // signed by another key
    assert_eq!(
        verify_with(&raw, &sign(&key(8), &raw), &current, MAC, &trust()),
        Err(ManifestError::BadSignature)
    );
    // the release key compiled in didn't sign the test manifest
    assert_eq!(
        verify(&raw, &sig, &current),
        Err(ManifestError::BadSignature)
    );
    // garbage that is signed is still refused
    let junk = b"not json".to_vec();
    assert!(matches!(
        verify_with(&junk, &sign(&key(7), &junk), &current, MAC, &trust()),
        Err(ManifestError::Unreadable(_))
    ));
}

#[test]
fn downgrades_betas_for_releases_and_other_hosts_are_refused() {
    let check = |version: &str, url: &str, current: &str| {
        let raw = manifest(version, url);
        verify_with(&raw, &sign(&key(7), &raw), &v(current), MAC, &trust())
    };
    let same = check("3.0.0", &mac_url("3.0.0"), "3.0.0");
    assert_eq!(same, Err(ManifestError::NotOffered("3.0.0".into())));
    assert!(matches!(
        check("2.8.1", &mac_url("2.8.1"), "3.0.0"),
        Err(ManifestError::NotOffered(_))
    ));
    assert!(matches!(
        check("3.1.0-beta.1", &mac_url("3.1.0"), "3.0.0"),
        Err(ManifestError::NotOffered(_))
    ));
    assert!(check("3.1.0-beta.1", &mac_url("3.1.0"), "3.0.0-beta.2").is_ok());
    assert!(matches!(
        check("three", &mac_url("3.1.0"), "3.0.0"),
        Err(ManifestError::NotOffered(_))
    ));
    for url in [
        "http://github.com/Beyond3345/Spectrum/releases/download/v3.1.0/a.tar.gz",
        "https://evil.example/Spectrum.app.tar.gz",
        "https://github.com.evil.example/a.tar.gz",
        "https://user@github.com/a.tar.gz",
        "https://github.com:8443/a.tar.gz",
        "file:///tmp/a.tar.gz",
    ] {
        assert_eq!(
            check("3.1.0", url, "3.0.0"),
            Err(ManifestError::BadUrl),
            "{url}"
        );
    }
    assert!(
        check(
            "3.1.0",
            "https://objects.githubusercontent.com/x/a.tar.gz",
            "3.0.0"
        )
        .is_ok()
    );
}

#[test]
fn a_bad_checksum_or_size_is_refused() {
    let current = v("3.0.0");
    for (sha, size) in [
        ("ab".repeat(31), 1),
        ("zz".repeat(32), 1),
        ("ab".repeat(32), 0),
        ("ab".repeat(32), MAX_ASSET + 1),
    ] {
        let raw = format!(
            r#"{{"version":"3.1.0","platforms":{{"{MAC}":{{"url":"{}","sha256":"{sha}","size":{size}}}}}}}"#,
            mac_url("3.1.0")
        )
        .into_bytes();
        assert_eq!(
            verify_with(&raw, &sign(&key(7), &raw), &current, MAC, &trust()),
            Err(ManifestError::BadAsset)
        );
    }
}

#[test]
fn fetched_beside_its_signature_and_a_missing_one_is_missing() {
    let raw = manifest("3.1.0", &mac_url("3.1.0"));
    let sig = sign(&key(7), &raw);
    let path = "/releases/latest/download/latest.json";
    let (base, heads) = serve(
        HashMap::from([
            (path.to_owned(), raw.clone()),
            (format!("{path}.sig"), format!("{sig}\n").into_bytes()),
        ]),
        true,
    );
    let url = manifest_url(&format!("{base}/releases/latest"));
    let release = run(fetch_with(&url, &v("3.0.0"), MAC, &trust())).unwrap();
    assert_eq!(release.version, v("3.1.0"));
    assert_eq!(heads.lock().unwrap().len(), 2);
    // a release from before manifests: no latest.json
    assert_eq!(
        run(fetch_with(
            &format!("{base}/none.json"),
            &v("3.0.0"),
            MAC,
            &trust()
        )),
        Err(ManifestError::Missing)
    );
    // a manifest without its signature is a bad signature, not a missing release
    let (unsigned, _) = serve(HashMap::from([(path.to_owned(), raw)]), true);
    assert_eq!(
        run(fetch_with(
            &manifest_url(&format!("{unsigned}/releases/latest")),
            &v("3.0.0"),
            MAC,
            &trust()
        )),
        Err(ManifestError::BadSignature)
    );
    let (huge, _) = serve(
        HashMap::from([(path.to_owned(), vec![b' '; MAX_MANIFEST + 1])]),
        true,
    );
    assert_eq!(
        run(fetch_with(
            &manifest_url(&format!("{huge}/releases/latest")),
            &v("3.0.0"),
            MAC,
            &trust()
        )),
        Err(ManifestError::TooLarge)
    );
}
