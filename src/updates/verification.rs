//! Stable versions, signed release manifests and Windows image checks.
use super::{CURRENT, MAX};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(super) fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut out = [0u32; 3];
    for slot in &mut out {
        let p = parts.next().context("Expected a stable release version.")?;
        ensure!(
            !(p.len() > 1 && p.starts_with('0')) && p.bytes().all(|b| b.is_ascii_digit()),
            "Expected a stable release version."
        );
        *slot = p.parse().context("Expected a stable release version.")?;
    }
    ensure!(parts.next().is_none(), "Expected a stable release version.");
    Ok(out)
}

fn decode<const N: usize>(text: &str) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    ensure!(
        text.len() == 2 * N && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid signing data."
    );
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)?;
    }
    Ok(bytes)
}

fn verify_signature(public: &str, message: &[u8], signature: &str) -> Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Security::Cryptography::*;
    let blob = decode::<72>(public.trim())?;
    let sig = decode::<64>(signature)?;
    let hash = Sha256::digest(message);
    let mut alg = null_mut();
    let mut key = null_mut();
    // CNG uses BCRYPT_ECCPUBLIC_BLOB keys and fixed-width P1363 signatures.
    // The buffers stay live for each synchronous call. Release both handles.
    unsafe {
        ensure!(
            BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_ECDSA_P256_ALGORITHM, null(), 0) == 0,
            "Cannot open Windows signature verification."
        );
        let imported = BCryptImportKeyPair(
            alg,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        ) == 0;
        let ok = imported
            && BCryptVerifySignature(key, null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        if imported {
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        ensure!(
            ok,
            "Update signature rejected. The installed app is unchanged."
        );
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub(super) version: String,
    pub(super) size: u64,
    pub(super) sha256: String,
    pub(super) signature: String,
}

// Check the PE header before asking Windows to launch an update. Old DOS
// images also start with MZ and can cause a modal compatibility prompt.
pub(super) fn x64_image(data: &[u8]) -> bool {
    if data.len() < 64 || !data.starts_with(b"MZ") {
        return false;
    }
    let offset = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    let Some(header) = data.get(offset..) else {
        return false;
    };
    header.starts_with(b"PE\0\0\x64\x86") && header.get(24..26) == Some(&[0x0b, 0x02])
}

impl Manifest {
    pub(super) fn verify(&self, tag: &str, public: &str) -> Result<()> {
        ensure!(
            self.version == tag && version(tag)? > version(CURRENT)?,
            "Release and update versions do not match."
        );
        ensure!((1..=MAX).contains(&self.size), "Invalid update size.");
        decode::<32>(&self.sha256)?;
        let message = format!(
            "Cineso Windows x64\n{}\n{}\n{}\n",
            self.version, self.size, self.sha256
        );
        verify_signature(public, message.as_bytes(), &self.signature)
    }

    pub(super) fn check_file(&self, data: &[u8]) -> Result<()> {
        ensure!(
            data.len() as u64 == self.size
                && x64_image(data)
                && format!("{:x}", Sha256::digest(data)) == self.sha256,
            "Update file is incomplete or changed. Nothing was installed."
        );
        Ok(())
    }
}
