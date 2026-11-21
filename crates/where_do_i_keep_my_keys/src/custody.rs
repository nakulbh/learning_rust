//! Where the key is allowed to live.
//!
//! A hardware wallet value in this lab stores an address, not a seed.
//! The signature comes back from outside the process. A multisig plan is the
//! class's answer to "what if the hardware vendor is also a bad assumption?":
//! no single key, and no single vendor, can move the funds.

use crate::boundary::{ApprovedSignature, Cluster, SignRequest};
use crate::error::Error;
use crate::secret::{SignatureBytes, SolanaAddress};

#[cfg(test)]
use crate::hd::derive_material;
#[cfg(test)]
use crate::secret::Phrase;

/// What you are trying to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseCase {
    /// Look at balances. Do not sign.
    ReadOnlyView,
    /// Experiments on devnet.
    DailyDevnet,
    /// Funds you cannot afford to lose to a browser extension.
    LongTermSavings,
    /// A group owns the funds.
    TeamTreasury {
        /// How many members the vault has. Must be at least 2.
        signers: u8,
    },
}

/// The custody choice for a [`UseCase`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustodyPlan {
    /// This machine stores addresses, not seeds.
    NoKeyOnThisMachine,
    /// A hot extension is acceptable only because the cluster is devnet.
    HotExtensionDevnetOnly,
    /// The seed stays on a device. The extension stores an address.
    Hardware,
    /// M of N. Majority, and at least 2.
    Multisig {
        /// Approvals required.
        threshold: u8,
        /// Members on the vault.
        signers: u8,
    },
}

/// Pick a place for the key.
///
/// # Errors
///
/// Returns [`Error::BadThreshold`] when a treasury has fewer than 2 signers.
pub fn plan_custody(use_case: UseCase) -> Result<CustodyPlan, Error> {
    match use_case {
        UseCase::ReadOnlyView => Ok(CustodyPlan::NoKeyOnThisMachine),
        UseCase::DailyDevnet => Ok(CustodyPlan::HotExtensionDevnetOnly),
        UseCase::LongTermSavings => Ok(CustodyPlan::Hardware),
        UseCase::TeamTreasury { signers } => {
            if signers < 2 {
                return Err(Error::BadThreshold);
            }
            let threshold = signers / 2 + 1;
            Ok(CustodyPlan::Multisig { threshold, signers })
        }
    }
}

/// An address the device has shown us. The seed is not in this struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareWallet {
    address: SolanaAddress,
}

impl HardwareWallet {
    /// Watch an address. There is no `from_phrase` on this type.
    #[must_use]
    pub const fn watch(address: SolanaAddress) -> Self {
        Self { address }
    }

    /// Address the device is expected to show on its screen.
    #[must_use]
    pub const fn address(self) -> SolanaAddress {
        self.address
    }

    /// Stage a request for the device. This does not sign.
    #[must_use]
    pub fn stage(&self, request: &SignRequest) -> PendingOnDevice {
        PendingOnDevice {
            address: self.address,
            cluster: request.cluster(),
            summary: request.summary().to_owned(),
        }
    }
}

/// A prompt that is waiting on the device, not on process memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingOnDevice {
    address: SolanaAddress,
    cluster: Cluster,
    summary: String,
}

impl PendingOnDevice {
    /// Summary the device (or this lab stand-in) showed.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Accept a signature the device returned.
    ///
    /// The signature is checked against the watched address. This type still
    /// has no seed to sign with.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadSignature`] when the bytes do not verify.
    pub fn accept_device_signature(
        self,
        message: &[u8],
        signature: SignatureBytes,
    ) -> Result<ApprovedSignature, Error> {
        signature.verify(&self.address, message)?;
        Ok(ApprovedSignature::from_parts(
            self.address,
            signature,
            self.cluster,
        ))
    }
}

/// Test stand-in for a secure element: sign with a phrase that the
/// [`HardwareWallet`] value never stores.
///
/// # Errors
///
/// Returns the same errors as phrase parsing and derivation.
#[cfg(test)]
fn sign_outside_the_process(
    phrase: &Phrase,
    account: crate::hd::AccountIndex,
    message: &[u8],
) -> Result<(SolanaAddress, SignatureBytes), Error> {
    let seed = phrase.to_seed("")?;
    let material = derive_material(&seed, account)?;
    let address = material.address();
    let signature = material.sign(message);
    Ok((address, signature))
}

#[cfg(test)]
mod tests {
    use super::{CustodyPlan, HardwareWallet, UseCase, plan_custody, sign_outside_the_process};
    use crate::boundary::{Cluster, SignRequest};
    use crate::hd::AccountIndex;
    use crate::secret::{BIP39_ZERO_ENTROPY_PHRASE, Phrase};

    #[test]
    fn task_06_small_rust_plans() {
        assert_eq!(
            plan_custody(UseCase::ReadOnlyView).expect("plan"),
            CustodyPlan::NoKeyOnThisMachine
        );
        assert_eq!(
            plan_custody(UseCase::DailyDevnet).expect("plan"),
            CustodyPlan::HotExtensionDevnetOnly
        );
        assert_eq!(
            plan_custody(UseCase::LongTermSavings).expect("plan"),
            CustodyPlan::Hardware
        );
        assert!(plan_custody(UseCase::TeamTreasury { signers: 1 }).is_err());
    }

    #[test]
    fn task_06_medium_hardware_verifies_a_signature_it_did_not_create() {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("vector");
        let account = AccountIndex::new(0).expect("index");
        let message = b"device-lab";
        let (address, signature) =
            sign_outside_the_process(&phrase, account, message).expect("element");
        let device = HardwareWallet::watch(address);
        let request = SignRequest::new(
            Cluster::Devnet,
            "lab",
            account,
            "send 1 SOL",
            message.to_vec(),
            None,
        )
        .expect("request");
        let pending = device.stage(&request);
        assert_eq!(pending.summary(), "send 1 SOL");
        let approved = pending
            .accept_device_signature(message, signature)
            .expect("device bytes");
        approved.verify(message).expect("verified");
        let rendered = format!("{device:?}");
        assert!(!rendered.contains("redacted"));
        assert!(!rendered.contains("abandon"));
    }

    #[test]
    fn task_07_small_solana_treasury_is_a_majority() {
        assert_eq!(
            plan_custody(UseCase::TeamTreasury { signers: 3 }).expect("plan"),
            CustodyPlan::Multisig {
                threshold: 2,
                signers: 3
            }
        );
        assert_eq!(
            plan_custody(UseCase::TeamTreasury { signers: 5 }).expect("plan"),
            CustodyPlan::Multisig {
                threshold: 3,
                signers: 5
            }
        );
    }
}
