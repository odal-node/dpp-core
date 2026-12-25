//! A public key as a Multikey: one short text that names its own key type.
//!
//! The form of `publicKeyMultibase` in W3C Controlled Identifiers v1.0 §2.2.2, and of
//! what follows `did:key:` in a `did:key`. It is `z`, the mark of base58btc, and then
//! the base58btc of two bytes that name the key type and the key itself.
//!
//! That section lists Ed25519, P-256 and P-384. P-521 is not in it, and is written the
//! same way: by its entry in the Multicodec table, as `did:key` writes it.

use super::algorithm::KeyAlgorithm;
use super::public_key::PublicKey;

/// The Multibase mark of base58btc, the only base a Multikey is written in.
const BASE58_BTC: char = 'z';

/// The most characters a Multikey of these algorithms has: `z`, and the base58btc of
/// the two bytes and a compressed P-521 point. Decoding takes time that grows with the
/// square of the length, so a longer text is refused unread.
const MAX_LEN: usize = 96;

/// Every algorithm that has a Multikey here.
const ALGORITHMS: [KeyAlgorithm; 4] = [
    KeyAlgorithm::Ed25519,
    KeyAlgorithm::EcdsaP256,
    KeyAlgorithm::EcdsaP384,
    KeyAlgorithm::EcdsaP521,
];

/// The two bytes that name an algorithm's public key in the Multicodec table, and the
/// length of the key after them. An EC key is the SEC1 compressed point.
const fn encoding(algorithm: KeyAlgorithm) -> ([u8; 2], usize) {
    match algorithm {
        KeyAlgorithm::Ed25519 => ([0xed, 0x01], 32),
        KeyAlgorithm::EcdsaP256 => ([0x80, 0x24], 33),
        KeyAlgorithm::EcdsaP384 => ([0x81, 0x24], 49),
        KeyAlgorithm::EcdsaP521 => ([0x82, 0x24], 67),
    }
}

impl PublicKey {
    /// Read a public key from a Multikey.
    ///
    /// `None` for a text that is not one, for a key type other than the four of
    /// [`KeyAlgorithm`], and for bytes that are not a point on the curve. The key type is
    /// read from the text itself, so a key cannot be taken for one of another algorithm.
    #[must_use]
    pub fn from_multikey(text: &str) -> Option<Self> {
        if text.len() > MAX_LEN {
            return None;
        }
        let bytes = bs58::decode(text.strip_prefix(BASE58_BTC)?)
            .into_vec()
            .ok()?;
        ALGORITHMS.into_iter().find_map(|algorithm| {
            let (code, key_len) = encoding(algorithm);
            let key = bytes.strip_prefix(&code)?;
            (key.len() == key_len).then(|| Self::from_bytes(algorithm, key).ok())?
        })
    }

    /// This key as a Multikey, which [`Self::from_multikey`] reads back.
    #[must_use]
    pub fn multikey(&self) -> String {
        let (code, key_len) = encoding(self.algorithm());
        let mut bytes = Vec::with_capacity(code.len() + key_len);
        bytes.extend_from_slice(&code);
        match self.algorithm() {
            KeyAlgorithm::Ed25519 => bytes.extend_from_slice(self.as_bytes()),
            KeyAlgorithm::EcdsaP256 | KeyAlgorithm::EcdsaP384 | KeyAlgorithm::EcdsaP521 => {
                // `0x04 ‖ x ‖ y`. The compressed form is `x` behind the parity of `y`.
                let point = self.as_bytes();
                bytes.push(0x02 | (point[point.len() - 1] & 1));
                bytes.extend_from_slice(&point[1..key_len]);
            }
        }
        format!("{BASE58_BTC}{}", bs58::encode(bytes).into_string())
    }
}
