//! Release signing for the self-updater (Blueprint 14). A release's `latest.json` is signed with the
//! release key, whose 32-byte Ed25519 seed CI reads (base64) from the `SPECTRUM_UPDATE_KEY` secret; the
//! app checks the signature against `assets/update-key.pub`. The seed's only other copy is the
//! maintainer's Keychain item "Spectrum update signing key".
//!
//! `cargo xtask update-key public` prints the public key for the seed in the environment.
//! `cargo xtask sign-manifest <file>` writes `<file>.sig` (base64 signature), refusing a seed that
//! doesn't match `assets/update-key.pub`, so a wrong secret fails the release and not the users.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer as _, SigningKey, VerifyingKey};

const ENV: &str = "SPECTRUM_UPDATE_KEY";

pub(crate) fn key_is_set() -> bool {
    std::env::var_os(ENV).is_some()
}

fn key_from(seed_b64: &str) -> anyhow::Result<SigningKey> {
    let seed: [u8; 32] = STANDARD
        .decode(seed_b64.trim())
        .with_context(|| format!("{ENV} isn't base64"))?
        .try_into()
        .map_err(|_| anyhow::anyhow!("{ENV} must decode to 32 bytes"))?;
    Ok(SigningKey::from_bytes(&seed))
}

fn key() -> anyhow::Result<SigningKey> {
    key_from(&std::env::var(ENV).with_context(|| format!("{ENV} isn't set"))?)
}

pub fn public_key() -> anyhow::Result<String> {
    Ok(STANDARD.encode(key()?.verifying_key().to_bytes()))
}

/// The committed public key.
fn committed() -> anyhow::Result<VerifyingKey> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/update-key.pub");
    let text = std::fs::read_to_string(&path).with_context(|| path.display().to_string())?;
    let bytes: [u8; 32] = STANDARD
        .decode(text.trim())?
        .try_into()
        .map_err(|_| anyhow::anyhow!("update-key.pub must decode to 32 bytes"))?;
    Ok(VerifyingKey::from_bytes(&bytes)?)
}

pub(crate) fn sign_bytes(
    key: &SigningKey,
    expected: &VerifyingKey,
    bytes: &[u8],
) -> anyhow::Result<String> {
    if key.verifying_key() != *expected {
        bail!("{ENV} doesn't match assets/update-key.pub");
    }
    let signature = key.sign(bytes);
    expected.verify_strict(bytes, &signature)?;
    Ok(STANDARD.encode(signature.to_bytes()))
}

/// The app's side, kept here so the test proves a signature written by `sign-manifest` verifies.
#[cfg(test)]
pub(crate) fn verify(expected: &VerifyingKey, bytes: &[u8], sig_b64: &str) -> bool {
    STANDARD
        .decode(sig_b64.trim())
        .ok()
        .and_then(|s| ed25519_dalek::Signature::from_slice(&s).ok())
        .is_some_and(|s| expected.verify_strict(bytes, &s).is_ok())
}

pub fn sign_manifest(file: &Path) -> anyhow::Result<PathBuf> {
    let bytes = std::fs::read(file).with_context(|| file.display().to_string())?;
    let signature = sign_bytes(&key()?, &committed()?, &bytes)?;
    let mut out = file.as_os_str().to_owned();
    out.push(".sig");
    let out = PathBuf::from(out);
    std::fs::write(&out, signature + "\n")?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signed_manifest_verifies_and_a_changed_one_or_wrong_key_does_not() {
        let key = key_from(&STANDARD.encode([7u8; 32])).unwrap();
        let public = key.verifying_key();
        let manifest = br#"{"version":"3.0.1"}"#;
        let sig = sign_bytes(&key, &public, manifest).unwrap();
        assert!(verify(&public, manifest, &sig));
        assert!(!verify(&public, br#"{"version":"3.0.2"}"#, &sig));
        let other = key_from(&STANDARD.encode([8u8; 32])).unwrap();
        assert!(sign_bytes(&other, &public, manifest).is_err());
        assert!(key_from("c2hvcnQ=").is_err());
    }

    #[test]
    fn the_committed_public_key_is_a_valid_key() {
        committed().unwrap();
    }
}
