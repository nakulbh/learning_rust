//! Failures a caller can hit while parsing phrases, paths, and sign requests.

/// Recoverable lab failure.
///
/// Library paths return this instead of panicking. A bad phrase or a rejected
/// signature is normal input, not a bug.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The words are not an English `BIP-39` phrase.
    #[error("phrase is not a valid english BIP-39 mnemonic")]
    InvalidMnemonic,

    /// Entropy was not 16, 20, 24, 28, or 32 bytes.
    #[error("entropy must be 16, 20, 24, 28, or 32 bytes")]
    InvalidEntropy,

    /// Passphrases in this lab are ASCII, so we do not need Unicode normalization.
    #[error("passphrase must be ascii in this lab")]
    PassphraseNotAscii,

    /// The string is not `m/44'/501'/account'/0'`.
    #[error("path `{path}` is not a solana account path m/44'/501'/account'/0'")]
    InvalidPath {
        /// The path that failed.
        path: String,
    },

    /// Ed25519 derivation only accepts hardened steps (`'`).
    #[error("path `{path}` has a non-hardened component; ed25519 refuses it")]
    SoftDerivation {
        /// The path that included a soft step.
        path: String,
    },

    /// Purpose was not 44 or the coin type was not Solana's 501.
    #[error("path `{path}` is not solana coin type 501 with purpose 44")]
    NotSolana {
        /// The path that named another coin.
        path: String,
    },

    /// Hardened indexes must fit in 31 bits.
    #[error("account index does not fit in a hardened derivation step")]
    AccountIndexTooLarge,

    /// `SLIP-0010` rejected the seed or path.
    #[error("could not derive an ed25519 key from this seed and path")]
    DerivationFailed,

    /// This helper refuses open-ended loops over a seed.
    #[error("this lab derives at most 8 accounts from one seed")]
    TooManyAccounts,

    /// Base58 text was not a 32-byte public key.
    #[error("address is not a 32-byte base58 public key")]
    InvalidAddress,

    /// Mainnet requests require [`crate::boundary::MainnetAck`].
    #[error("mainnet request refused without an explicit acknowledgement")]
    MainnetRefused,

    /// A signer needs something to show the human and something to sign.
    #[error("a sign request needs a dapp name, a human summary, and bytes to sign")]
    EmptySignRequest,

    /// Signature bytes did not verify for this address and message.
    #[error("signature did not verify")]
    BadSignature,

    /// The human dismissed the preview.
    #[error("the signer rejected the request")]
    Rejected,

    /// The same public key was listed twice.
    #[error("duplicate address in the list")]
    DuplicateAddress,

    /// A multisig threshold must be between 1 and the signer count.
    #[error("threshold must be at least 1 and at most the signer count")]
    BadThreshold,

    /// An approval arrived from a key that is not on the vault.
    #[error("signer {signer} is not a member of this multisig")]
    UnknownSigner {
        /// Base58 address that tried to approve.
        signer: String,
    },

    /// The same member tried to approve twice.
    #[error("this signer already approved the proposal")]
    DuplicateApproval,

    /// Not enough distinct members have approved.
    #[error("multisig needs {need} approvals, has {have}")]
    ThresholdNotMet {
        /// Approvals required.
        need: u8,
        /// Approvals collected.
        have: usize,
    },

    /// A watch list or portfolio was built with no addresses.
    #[error("the watch list needs at least one address")]
    EmptyWatchlist,

    /// A watched address had no `SOL` balance in the data we were given.
    ///
    /// Missing data is not a zero balance. A dropped `RPC` response must not
    /// look like an empty account.
    #[error("watched address {address} has no sol balance")]
    MissingBalance {
        /// Base58 address that was missing.
        address: String,
    },

    /// `getBalance` JSON was missing `result.value` or carried an `RPC` error.
    #[error("balance response was not a successful getBalance result")]
    BadRpc,

    /// Token JSON was missing a field or used a bad address.
    #[error("token balance response was not usable")]
    BadToken,

    /// Token decimals must be 0 through 18 so the scale fits in `u64`.
    #[error("token decimals must be between 0 and 18")]
    BadDecimals,

    /// Adding lamports wrapped past `u64::MAX`.
    #[error("lamport total overflowed u64")]
    Overflow,
}
