//! Phrase, seed, and account key.
//!
//! The phrase is the paper backup. The seed is 64 bytes derived from that
//! phrase. Each Solana account then takes 32 bytes from [`SLIP-0010`] on the
//! path `m/44'/501'/account'/0'`.
//!
//! [`Debug`] redacts the phrase and the seed. The words come back only from
//! [`Phrase::backup_words`], which is the method you would have to call on
//! purpose. Nothing in this module writes those bytes to disk.
//!
//! [`SLIP-0010`]: https://github.com/satoshilabs/slips/blob/master/slip-0010.md

use core::fmt;
use std::str::FromStr;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::Error;

/// Published `BIP-39` vector for 16 zero bytes of entropy.
///
/// This phrase is public. Do not send funds to any address derived from it.
pub const BIP39_ZERO_ENTROPY_PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Length of a `BIP-39` seed, in bytes.
pub const BIP39_SEED_LEN: usize = 64;

/// Length of the ed25519 seed Solana signs with, in bytes.
pub const ED25519_SEED_LEN: usize = 32;

/// English `BIP-39` phrase.
///
/// The wallet does not need to keep this. It needs the [`Seed`]. You keep the
/// phrase somewhere that is not the hot process, if you keep it at all.
pub struct Phrase {
    mnemonic: bip39::Mnemonic,
}

impl fmt::Debug for Phrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Phrase")
            .field("words", &"<redacted>")
            .field("word_count", &self.mnemonic.word_count())
            .finish()
    }
}

impl Phrase {
    /// Parse an English `BIP-39` phrase.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidMnemonic`] when a word is unknown or the
    /// checksum word does not match.
    pub fn parse(phrase: &str) -> Result<Self, Error> {
        let mnemonic = bip39::Mnemonic::parse_in_normalized(bip39::Language::English, phrase)
            .map_err(|_| Error::InvalidMnemonic)?;
        Ok(Self { mnemonic })
    }

    /// Build a phrase from entropy.
    ///
    /// This crate does not read the operating-system random number generator.
    /// A lab that prints a fresh phrase into a terminal scrollback is a key leak.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidEntropy`] when the length is not one `BIP-39` accepts.
    pub fn from_entropy(entropy: &[u8]) -> Result<Self, Error> {
        let mnemonic = bip39::Mnemonic::from_entropy(entropy).map_err(|_| Error::InvalidEntropy)?;
        Ok(Self { mnemonic })
    }

    /// Number of words in the backup.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.mnemonic.word_count()
    }

    /// The paper backup.
    ///
    /// Do not log this. [`Debug`] redacts the phrase on purpose, and this
    /// method is the only way back to the words.
    #[must_use]
    pub fn backup_words(&self) -> String {
        self.mnemonic.to_string()
    }

    /// `PBKDF2` the phrase into a 64-byte seed.
    ///
    /// An empty passphrase matches a wallet that does not use a 25th word.
    /// The same words with a different passphrase are a different seed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::PassphraseNotAscii`] when the passphrase is not ASCII.
    /// This lab skips Unicode normalization, so a non-ASCII passphrase would
    /// not match other wallets byte for byte.
    pub fn to_seed(&self, passphrase: &str) -> Result<Seed, Error> {
        if !passphrase.is_ascii() {
            return Err(Error::PassphraseNotAscii);
        }
        let bytes = self.mnemonic.to_seed_normalized(passphrase);
        Ok(Seed { bytes })
    }
}

/// 64-byte `BIP-39` seed. Cleared on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Seed {
    bytes: [u8; BIP39_SEED_LEN],
}

impl fmt::Debug for Seed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Seed(<redacted>)")
    }
}

impl Seed {
    /// Seed length. Always [`BIP39_SEED_LEN`].
    #[must_use]
    pub const fn len(&self) -> usize {
        BIP39_SEED_LEN
    }

    /// Whether the seed is empty. A fixed 64-byte seed is not.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub(crate) fn as_bytes(&self) -> &[u8; BIP39_SEED_LEN] {
        &self.bytes
    }
}

/// 32-byte ed25519 seed for one Solana account. Cleared on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SigningMaterial {
    bytes: [u8; ED25519_SEED_LEN],
}

impl fmt::Debug for SigningMaterial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SigningMaterial(<redacted>)")
    }
}

impl SigningMaterial {
    pub(crate) fn from_bytes(bytes: [u8; ED25519_SEED_LEN]) -> Self {
        Self { bytes }
    }

    /// Solana address for this account key.
    ///
    /// The address is the ed25519 verifying key, base58 encoded. It is public.
    #[must_use]
    pub fn address(&self) -> SolanaAddress {
        let key = SigningKey::from_bytes(&self.bytes);
        SolanaAddress::from_verifying_bytes(key.verifying_key().to_bytes())
    }

    pub(crate) fn sign(&self, message: &[u8]) -> SignatureBytes {
        let key = SigningKey::from_bytes(&self.bytes);
        SignatureBytes(key.sign(message).to_bytes())
    }
}

/// Solana public key. Safe to log, store, and send to an `RPC`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SolanaAddress([u8; 32]);

impl SolanaAddress {
    pub(crate) const fn from_verifying_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Parse a base58 Solana address.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidAddress`] when the text is not base58 or is
    /// not exactly 32 bytes after decoding.
    pub fn from_base58(text: &str) -> Result<Self, Error> {
        let bytes = bs58::decode(text)
            .into_vec()
            .map_err(|_| Error::InvalidAddress)?;
        let bytes: [u8; 32] = bytes.try_into().map_err(|_| Error::InvalidAddress)?;
        Ok(Self(bytes))
    }

    /// Base58 text used by wallets and explorers.
    #[must_use]
    pub fn to_base58(self) -> String {
        bs58::encode(self.0).into_string()
    }

    /// Raw verifying-key bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for SolanaAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_base58())
    }
}

impl fmt::Debug for SolanaAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("SolanaAddress")
            .field(&self.to_base58())
            .finish()
    }
}

impl FromStr for SolanaAddress {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_base58(text)
    }
}

/// Detached ed25519 signature. Signatures are public. Keys are not.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SignatureBytes(pub(crate) [u8; 64]);

impl fmt::Debug for SignatureBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("SignatureBytes")
            .field(&"<64-bytes>")
            .finish()
    }
}

impl SignatureBytes {
    /// Check this signature against a public address and the exact bytes that were signed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadSignature`] when the address is not an ed25519 point
    /// or the signature does not match the message.
    pub fn verify(self, address: &SolanaAddress, message: &[u8]) -> Result<(), Error> {
        let key = VerifyingKey::from_bytes(address.as_bytes()).map_err(|_| Error::BadSignature)?;
        let signature = Signature::from_bytes(&self.0);
        key.verify(message, &signature)
            .map_err(|_| Error::BadSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BIP39_SEED_LEN, BIP39_ZERO_ENTROPY_PHRASE, ED25519_SEED_LEN, Phrase, SigningMaterial,
    };

    fn hex_to_bytes(hex_str: &str) -> Vec<u8> {
        (0..hex_str.len())
            .step_by(2)
            .map(|start| u8::from_str_radix(&hex_str[start..start + 2], 16).expect("hex digit"))
            .collect()
    }

    #[test]
    fn task_03_small_rust_checksum_word() {
        let twelve_abandons = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
        assert!(Phrase::parse(twelve_abandons).is_err());
    }

    #[test]
    fn task_03_small_rust_debug_redacts_the_phrase() {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("test vector");
        let rendered = format!("{phrase:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("abandon"));
        assert_eq!(phrase.backup_words(), BIP39_ZERO_ENTROPY_PHRASE);
        assert_eq!(phrase.word_count(), 12);
    }

    #[test]
    fn task_03_small_solana_seed_is_64_bytes() {
        let phrase = Phrase::from_entropy(&[0_u8; 16]).expect("16 bytes is 12 words");
        let seed = phrase.to_seed("").expect("empty passphrase");
        assert_eq!(seed.len(), BIP39_SEED_LEN);
        assert_eq!(ED25519_SEED_LEN, 32);
        let expected = hex_to_bytes(
            "5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc19a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4",
        );
        assert_eq!(seed.as_bytes().as_slice(), expected.as_slice());
        let rendered = format!("{seed:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("5eb00bbd"));
    }

    #[test]
    fn task_03_small_solana_passphrase_changes_the_seed() {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("test vector");
        let empty = phrase.to_seed("").expect("empty");
        let trezor = phrase.to_seed("TREZOR").expect("ascii passphrase");
        assert_ne!(empty.as_bytes(), trezor.as_bytes());
        let expected = hex_to_bytes(
            "c55257c360c07c72029aebc1b53c05ed0362ada38ead3e3e9efa3708e53495531f09a6987599d18264c1e1c92f2cf141630c7a3c4ab7c81b2f001698e7463b04",
        );
        assert_eq!(trezor.as_bytes().as_slice(), expected.as_slice());
        assert!(phrase.to_seed("café").is_err());
    }

    #[test]
    fn task_03_medium_sign_round_trip_does_not_debug_the_key() {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("test vector");
        let material = SigningMaterial::from_bytes([7_u8; 32]);
        let message = b"lab message";
        let signature = material.sign(message);
        let address = material.address();
        signature.verify(&address, message).expect("round trip");
        assert!(signature.verify(&address, b"other message").is_err());
        let rendered = format!("{material:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("070707"));
        let _seed = phrase.to_seed("").expect("seed");
    }
}
