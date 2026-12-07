//! Ed25519 verification (ime-core's `Ed25519.verify`): S below the group order, R compared as its canonical encoding;
//! the keys are ours, so how a malformed public key would be read never matters.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};

pub const KEY_SIZE: usize = 32;
pub const SIGNATURE_SIZE: usize = 64;

/// False for anything malformed.
pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(sig)) = (<[u8; KEY_SIZE]>::try_from(public_key), <[u8; SIGNATURE_SIZE]>::try_from(signature))
    else {
        return false;
    };
    let Ok(key) = VerifyingKey::from_bytes(&key) else { return false };
    key.verify(message, &Signature::from_bytes(&sig)).is_ok()
}
