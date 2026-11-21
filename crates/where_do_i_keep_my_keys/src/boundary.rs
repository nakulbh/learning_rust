//! The signing boundary.
//!
//! A dapp builds a [`SignRequest`]. It does not receive a seed.
//! A locked extension cannot preview or confirm. An unlocked extension can,
//! and only after the request has been wrapped in a [`Preview`] the human can read.
//!
//! What the human reads (`summary`) is not what gets signed (`message`).
//! A real wallet shows a decoded transaction. This lab keeps those two values
//! distinct so you can see the gap.

use core::fmt;
use core::marker::PhantomData;

use crate::error::Error;
use crate::hd::{AccountIndex, derive_material};
use crate::secret::{Phrase, Seed, SignatureBytes, SolanaAddress};

/// Which cluster a request is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cluster {
    /// A validator on this machine.
    Localnet,
    /// Shared test cluster. Today's default.
    Devnet,
    /// Real funds. Requires [`MainnetAck`].
    Mainnet,
}

impl fmt::Display for Cluster {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Localnet => "localnet",
            Self::Devnet => "devnet",
            Self::Mainnet => "mainnet",
        })
    }
}

/// Explicit "I mean mainnet" value.
///
/// There is no [`Default`] impl. You have to call [`MainnetAck::acknowledge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainnetAck {
    _private: (),
}

impl MainnetAck {
    /// Record that the caller asked for mainnet on purpose.
    #[must_use]
    pub const fn acknowledge() -> Self {
        Self { _private: () }
    }
}

/// Bytes a dapp wants signed, plus the text a human should read first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignRequest {
    dapp: String,
    cluster: Cluster,
    account: AccountIndex,
    summary: String,
    message: Vec<u8>,
}

impl SignRequest {
    /// Build a request.
    ///
    /// Mainnet is refused unless `mainnet` is [`Some`]. Devnet and localnet
    /// ignore that value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::MainnetRefused`] for mainnet without an acknowledgement.
    /// Returns [`Error::EmptySignRequest`] when the dapp name, summary, or
    /// message is empty.
    pub fn new(
        cluster: Cluster,
        dapp: impl Into<String>,
        account: AccountIndex,
        summary: impl Into<String>,
        message: Vec<u8>,
        mainnet: Option<MainnetAck>,
    ) -> Result<Self, Error> {
        let dapp = dapp.into();
        let summary = summary.into();
        if dapp.is_empty() || summary.is_empty() || message.is_empty() {
            return Err(Error::EmptySignRequest);
        }
        if cluster == Cluster::Mainnet && mainnet.is_none() {
            return Err(Error::MainnetRefused);
        }
        Ok(Self {
            dapp,
            cluster,
            account,
            summary,
            message,
        })
    }

    /// Dapp that asked for the signature.
    #[must_use]
    pub fn dapp(&self) -> &str {
        &self.dapp
    }

    /// Cluster the dapp claims to be using.
    #[must_use]
    pub const fn cluster(&self) -> Cluster {
        self.cluster
    }

    /// Account index the dapp wants.
    #[must_use]
    pub const fn account(&self) -> AccountIndex {
        self.account
    }

    /// Text the extension shows the human.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Exact bytes that will be signed. Not the summary.
    #[must_use]
    pub fn message(&self) -> &[u8] {
        &self.message
    }
}

/// What an unlocked wallet shows before it signs.
///
/// This value holds no seed. Logging it does not reveal key material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    dapp: String,
    summary: String,
    cluster: Cluster,
    address: SolanaAddress,
    message: Vec<u8>,
    account: AccountIndex,
}

impl Preview {
    /// Dapp name shown in the prompt.
    #[must_use]
    pub fn dapp(&self) -> &str {
        &self.dapp
    }

    /// Human-readable summary. This string is not the signed message.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Cluster shown in the prompt.
    #[must_use]
    pub const fn cluster(&self) -> Cluster {
        self.cluster
    }

    /// Address that will sign, derived inside the wallet.
    #[must_use]
    pub const fn address(&self) -> SolanaAddress {
        self.address
    }
}

/// A signature that has already left the wallet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedSignature {
    address: SolanaAddress,
    signature: SignatureBytes,
    cluster: Cluster,
}

impl ApprovedSignature {
    /// Address that produced the signature.
    #[must_use]
    pub const fn address(&self) -> SolanaAddress {
        self.address
    }

    /// Cluster the wallet agreed to.
    #[must_use]
    pub const fn cluster(&self) -> Cluster {
        self.cluster
    }

    pub(crate) const fn from_parts(
        address: SolanaAddress,
        signature: SignatureBytes,
        cluster: Cluster,
    ) -> Self {
        Self {
            address,
            signature,
            cluster,
        }
    }

    /// Verify the signature over `message`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadSignature`] when the bytes do not match.
    pub fn verify(&self, message: &[u8]) -> Result<(), Error> {
        self.signature.verify(&self.address, message)
    }
}

/// Hot wallet: the seed lives in this process.
///
/// Not [`Clone`]. Copying a seed should be a decision, and a derived `Clone`
/// would hide that decision. Moves still copy the bytes; [`Seed`] clears the
/// copy it still owns when it drops.
pub struct HotWallet {
    seed: Seed,
}

impl fmt::Debug for HotWallet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HotWallet")
            .field("seed", &self.seed)
            .finish()
    }
}

impl HotWallet {
    /// Keep the seed. The caller keeps the phrase, if anyone does.
    ///
    /// # Errors
    ///
    /// Returns [`Error::PassphraseNotAscii`] only if the empty passphrase were
    /// rejected. It is ASCII, so this succeeds for every valid [`Phrase`].
    pub fn from_phrase(phrase: &Phrase) -> Result<Self, Error> {
        Ok(Self {
            seed: phrase.to_seed("")?,
        })
    }

    /// Public address for one account. No signature is produced.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DerivationFailed`] when the path cannot be derived.
    pub fn address(&self, account: AccountIndex) -> Result<SolanaAddress, Error> {
        Ok(derive_material(&self.seed, account)?.address())
    }

    /// Addresses only, for a screen that must not be able to sign.
    ///
    /// # Errors
    ///
    /// Returns [`Error::EmptyWatchlist`] when `accounts` is empty.
    /// Returns [`Error::DuplicateAddress`] when the same address appears twice.
    /// Returns [`Error::DerivationFailed`] when a path cannot be derived.
    pub fn watch(&self, accounts: &[AccountIndex]) -> Result<ReadOnlyWallet, Error> {
        let mut addresses = Vec::with_capacity(accounts.len());
        for account in accounts {
            addresses.push(self.address(*account)?);
        }
        ReadOnlyWallet::new(addresses)
    }

    /// Derive the address and package what the human should see.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DerivationFailed`] when the account key cannot be derived.
    pub fn preview(&self, request: &SignRequest) -> Result<Preview, Error> {
        let address = self.address(request.account)?;
        Ok(Preview {
            dapp: request.dapp.clone(),
            summary: request.summary.clone(),
            cluster: request.cluster,
            address,
            message: request.message.clone(),
            account: request.account,
        })
    }

    /// Sign the preview's message. The summary is not the message.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DerivationFailed`] when the account key cannot be derived
    /// or no longer matches the preview.
    // The preview is moved in so the same screen cannot be confirmed twice.
    #[allow(clippy::needless_pass_by_value)]
    pub fn confirm(&self, preview: Preview) -> Result<ApprovedSignature, Error> {
        let material = derive_material(&self.seed, preview.account)?;
        let address = material.address();
        if address != preview.address {
            return Err(Error::DerivationFailed);
        }
        let signature = material.sign(&preview.message);
        Ok(ApprovedSignature {
            address,
            signature,
            cluster: preview.cluster,
        })
    }
}

/// Addresses without key material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnlyWallet {
    addresses: Vec<SolanaAddress>,
}

impl ReadOnlyWallet {
    /// Watch these addresses.
    ///
    /// # Errors
    ///
    /// Returns [`Error::EmptyWatchlist`] when the list is empty.
    /// Returns [`Error::DuplicateAddress`] when an address is repeated.
    pub fn new(addresses: Vec<SolanaAddress>) -> Result<Self, Error> {
        if addresses.is_empty() {
            return Err(Error::EmptyWatchlist);
        }
        if has_duplicate(&addresses) {
            return Err(Error::DuplicateAddress);
        }
        Ok(Self { addresses })
    }

    /// Watched addresses, in the order they were given.
    #[must_use]
    pub fn addresses(&self) -> &[SolanaAddress] {
        &self.addresses
    }
}

fn has_duplicate(addresses: &[SolanaAddress]) -> bool {
    let mut sorted = addresses.to_vec();
    sorted.sort_unstable();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

/// Marker: the extension has not been unlocked.
#[derive(Debug)]
pub struct Locked;

/// Marker: the extension may preview and confirm.
///
/// Unlocking here does not check a password. A real extension stores a slow
/// password hash (`scrypt` or `argon2`), not the phrase. Today's lesson is the
/// state change: [`Locked`] has no `preview` or `confirm`.
#[derive(Debug)]
pub struct Unlocked;

/// Browser-extension shaped owner of a [`HotWallet`].
///
/// The page never receives this type's seed. It receives `&Extension<Unlocked>`
/// at most, and that reference only previews and confirms.
pub struct Extension<State> {
    wallet: HotWallet,
    state: PhantomData<State>,
}

impl<State> fmt::Debug for Extension<State> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Extension")
            .field("wallet", &self.wallet)
            .finish_non_exhaustive()
    }
}

impl Extension<Locked> {
    /// The extension process owns the hot wallet. The page does not.
    #[must_use]
    pub fn new(wallet: HotWallet) -> Self {
        Self {
            wallet,
            state: PhantomData,
        }
    }

    /// Move the seed into the unlocked state.
    ///
    /// This consumes `self`, so the locked and unlocked values cannot both exist.
    #[must_use]
    pub fn unlock_for_lab(self) -> Extension<Unlocked> {
        Extension {
            wallet: self.wallet,
            state: PhantomData,
        }
    }
}

impl Extension<Unlocked> {
    /// Put the seed back behind the lock. Consumes the unlocked extension.
    #[must_use]
    pub fn lock(self) -> Extension<Locked> {
        Extension {
            wallet: self.wallet,
            state: PhantomData,
        }
    }

    /// Show the human what the dapp is asking for.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DerivationFailed`] when the account key cannot be derived.
    pub fn preview(&self, request: &SignRequest) -> Result<Preview, Error> {
        self.wallet.preview(request)
    }

    /// Sign after a preview. There is no `confirm` that skips the preview,
    /// because `confirm` takes the preview by value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DerivationFailed`] when the account key cannot be derived.
    // The preview is moved in so the same screen cannot be confirmed twice.
    #[allow(clippy::needless_pass_by_value)]
    pub fn confirm(&self, preview: Preview) -> Result<ApprovedSignature, Error> {
        self.wallet.confirm(preview)
    }
}

/// Drop a preview without signing.
///
/// # Errors
///
/// Always returns [`Error::Rejected`]. The error is the result, so a caller
/// cannot ignore it by accident as easily as a bare `()`.
// Taking the preview by value drops it. A shared reference would leave it signable.
#[allow(clippy::needless_pass_by_value)]
pub fn reject_preview(_preview: Preview) -> Result<ApprovedSignature, Error> {
    Err(Error::Rejected)
}

/// A web page. It can build requests. It cannot hold a seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserPage {
    dapp: &'static str,
}

impl BrowserPage {
    /// A page for this dapp name.
    #[must_use]
    pub const fn new(dapp: &'static str) -> Self {
        Self { dapp }
    }

    /// Devnet request for a lab swap. The summary and the signed bytes differ.
    ///
    /// # Errors
    ///
    /// Returns [`Error::EmptySignRequest`] when `dapp` is empty.
    pub fn swap_request(&self, account: AccountIndex) -> Result<SignRequest, Error> {
        SignRequest::new(
            Cluster::Devnet,
            self.dapp,
            account,
            "swap 1 SOL for USDC",
            b"lab-swap-v1".to_vec(),
            None,
        )
    }
}

/// Jobs a chain can host.
///
/// Bitcoin-style chains do one of these. Ethereum's idea, which Solana also
/// uses, is that the other jobs are programs on the same chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChainJob {
    /// The native asset only.
    NativeCoin,
    /// A token the protocol authors did not ship.
    CustomToken,
    /// A token that tries to hold a peg.
    Stablecoin,
    /// Swap one asset for another.
    Exchange,
    /// Borrow against a deposit.
    Lending,
}

/// Whether this job fits on a chain that only tracks one native coin.
#[must_use]
pub const fn fits_on_single_asset_chain(job: ChainJob) -> bool {
    matches!(job, ChainJob::NativeCoin)
}

/// Where the job's rules run.
///
/// A native coin does not need a program. Every other job in this list is a
/// Solana program, and those programs are usually written in Rust.
#[must_use]
pub const fn where_the_rules_run(job: ChainJob) -> &'static str {
    match job {
        ChainJob::NativeCoin => "the chain tracks the coin; there is no extra program",
        ChainJob::CustomToken | ChainJob::Stablecoin | ChainJob::Exchange | ChainJob::Lending => {
            "a solana program, usually written in Rust"
        }
    }
}

/// The three pieces the class uses to describe a dapp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DappLayers {
    /// On-chain program. On Solana this is usually Rust.
    pub program: &'static str,
    /// Library that builds instructions for that program.
    pub client: &'static str,
    /// Interface that asks a wallet to sign. It does not hold the seed.
    pub frontend: &'static str,
}

/// Solana's version of the three layers.
#[must_use]
pub const fn solana_dapp_layers() -> DappLayers {
    DappLayers {
        program: "on-chain program, usually Rust",
        client: "client that builds instructions",
        frontend: "interface that asks a wallet to sign",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BrowserPage, ChainJob, Cluster, Extension, HotWallet, MainnetAck, SignRequest,
        fits_on_single_asset_chain, reject_preview, solana_dapp_layers, where_the_rules_run,
    };
    use crate::hd::AccountIndex;
    use crate::secret::BIP39_ZERO_ENTROPY_PHRASE;
    use crate::secret::Phrase;

    fn account() -> AccountIndex {
        AccountIndex::new(0).expect("zero")
    }

    fn wallet() -> HotWallet {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("vector");
        HotWallet::from_phrase(&phrase).expect("phrase")
    }

    #[test]
    fn task_02_small_rust_programs_cover_the_other_jobs() {
        assert!(fits_on_single_asset_chain(ChainJob::NativeCoin));
        assert!(!fits_on_single_asset_chain(ChainJob::CustomToken));
        assert!(!fits_on_single_asset_chain(ChainJob::Stablecoin));
        assert!(!fits_on_single_asset_chain(ChainJob::Exchange));
        assert!(!fits_on_single_asset_chain(ChainJob::Lending));
    }

    #[test]
    fn task_02_small_solana_programs_are_rust() {
        assert!(where_the_rules_run(ChainJob::NativeCoin).contains("no extra program"));
        assert!(where_the_rules_run(ChainJob::Exchange).contains("Rust"));
        assert!(where_the_rules_run(ChainJob::Stablecoin).contains("Rust"));
    }

    #[test]
    fn task_04_small_solana_three_layers() {
        let layers = solana_dapp_layers();
        assert!(layers.program.contains("Rust"));
        assert!(layers.client.contains("instructions"));
        assert!(layers.frontend.contains("sign"));
    }

    #[test]
    fn task_05_small_rust_mainnet_needs_an_ack() {
        let denied = SignRequest::new(
            Cluster::Mainnet,
            "lab",
            account(),
            "send",
            b"bytes".to_vec(),
            None,
        );
        assert!(denied.is_err());
        let allowed = SignRequest::new(
            Cluster::Mainnet,
            "lab",
            account(),
            "send",
            b"bytes".to_vec(),
            Some(MainnetAck::acknowledge()),
        );
        assert!(allowed.is_ok());
        assert!(
            SignRequest::new(
                Cluster::Devnet,
                "",
                account(),
                "send",
                b"bytes".to_vec(),
                None
            )
            .is_err()
        );
    }

    #[test]
    fn task_05_small_solana_summary_is_not_the_signed_bytes() {
        let extension = Extension::new(wallet()).unlock_for_lab();
        let request = BrowserPage::new("lab-dex")
            .swap_request(account())
            .expect("request");
        let preview = extension.preview(&request).expect("preview");
        assert_eq!(preview.summary(), "swap 1 SOL for USDC");
        assert_ne!(preview.summary().as_bytes(), request.message());
        let signature = extension.confirm(preview).expect("confirm");
        signature.verify(request.message()).expect("signed bytes");
        assert!(signature.verify(b"swap 1 SOL for USDC").is_err());
        assert_eq!(signature.cluster(), Cluster::Devnet);
        let rendered = format!("{extension:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("abandon"));
    }

    #[test]
    fn task_05_medium_reject_does_not_sign() {
        let extension = Extension::new(wallet()).unlock_for_lab();
        let request = BrowserPage::new("lab-dex")
            .swap_request(account())
            .expect("request");
        let preview = extension.preview(&request).expect("preview");
        let rejected = reject_preview(preview);
        assert!(rejected.is_err());
        let locked = extension.lock();
        let rendered = format!("{locked:?}");
        assert!(rendered.contains("redacted"));
    }

    #[test]
    fn task_09_small_rust_read_only_has_addresses_only() {
        let hot = wallet();
        let watched = hot.watch(&[account()]).expect("watch");
        assert_eq!(watched.addresses().len(), 1);
        let rendered = format!("{watched:?}");
        assert!(!rendered.contains("redacted"));
        assert!(!rendered.contains("Seed"));
    }
}
