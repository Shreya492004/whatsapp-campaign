//! Encryption for secrets stored in the database (Meta access tokens):
//! AES-256-GCM with a random 96-bit nonce, stored as nonce || ciphertext.

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{AeadCore, Aes256Gcm, Key, Nonce};

pub struct SecretBox {
    cipher: Aes256Gcm,
}

impl SecretBox {
    pub fn new(key: &[u8; 32]) -> Self {
        Self {
            cipher: Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key)),
        }
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> anyhow::Result<Vec<u8>> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let mut out = nonce.to_vec();
        out.extend(
            self.cipher
                .encrypt(&nonce, plaintext)
                .map_err(|_| anyhow::anyhow!("encryption failed"))?,
        );
        Ok(out)
    }

    pub fn decrypt(&self, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(sealed.len() > 12, "sealed value is too short");
        let (nonce, ciphertext) = sealed.split_at(12);
        self.cipher
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .map_err(|_| anyhow::anyhow!("decryption failed (wrong key or tampered value)"))
    }

    pub fn decrypt_string(&self, sealed: &[u8]) -> anyhow::Result<String> {
        Ok(String::from_utf8(self.decrypt(sealed)?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_tamper() {
        let b = SecretBox::new(&[7u8; 32]);
        let sealed = b.encrypt(b"EAAG-token").unwrap();
        assert_ne!(&sealed[12..], b"EAAG-token");
        assert_eq!(b.decrypt_string(&sealed).unwrap(), "EAAG-token");
        let mut bad = sealed.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(b.decrypt(&bad).is_err());
        assert!(SecretBox::new(&[8u8; 32]).decrypt(&sealed).is_err());
    }
}
