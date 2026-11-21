//! A tiny model of a Solana multisig.
//!
//! On Solana the vault is a program (`Squads` is the common one). The program
//! holds authority over the funds, stores the proposal, counts signatures, and
//! runs the instruction once `M` of `N` members have approved.
//!
//! This module is that state machine with none of the networking. It cannot
//! move real lamports.

use crate::error::Error;
use crate::secret::SolanaAddress;

/// What the vault is being asked to do, once the threshold is met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instruction {
    /// Record a SOL send. Nothing is broadcast.
    SendSol {
        /// Destination address.
        to: SolanaAddress,
        /// Lamports to record. This lab does not subtract a balance.
        lamports: u64,
    },
    /// Change how many approvals the next proposal will need.
    ChangeThreshold {
        /// New threshold. Checked against the member count when the proposal opens.
        new_threshold: u8,
    },
}

/// N members, M required approvals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Multisig {
    signers: Vec<SolanaAddress>,
    threshold: u8,
}

impl Multisig {
    /// Create a vault.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadThreshold`] when `threshold` is 0 or above the
    /// signer count. Returns [`Error::DuplicateAddress`] when a signer is repeated.
    pub fn new(signers: Vec<SolanaAddress>, threshold: u8) -> Result<Self, Error> {
        if signers.is_empty()
            || usize::from(threshold) == 0
            || usize::from(threshold) > signers.len()
        {
            return Err(Error::BadThreshold);
        }
        if has_duplicate(&signers) {
            return Err(Error::DuplicateAddress);
        }
        Ok(Self { signers, threshold })
    }

    /// Member addresses.
    #[must_use]
    pub fn signers(&self) -> &[SolanaAddress] {
        &self.signers
    }

    /// Approvals required.
    #[must_use]
    pub const fn threshold(&self) -> u8 {
        self.threshold
    }
}

/// One proposal against a vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    members: Vec<SolanaAddress>,
    threshold: u8,
    instruction: Instruction,
    approvals: Vec<SolanaAddress>,
}

impl Proposal {
    /// Open a proposal. No one has approved it yet.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadThreshold`] when a threshold change does not fit the vault.
    pub fn open(vault: &Multisig, instruction: Instruction) -> Result<Self, Error> {
        if let Instruction::ChangeThreshold { new_threshold } = instruction {
            if new_threshold == 0 || usize::from(new_threshold) > vault.signers.len() {
                return Err(Error::BadThreshold);
            }
        }
        Ok(Self {
            members: vault.signers.clone(),
            threshold: vault.threshold,
            instruction,
            approvals: Vec::new(),
        })
    }

    /// Record one member's approval.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownSigner`] when `signer` is not a member.
    /// Returns [`Error::DuplicateApproval`] when that member already approved.
    pub fn approve(&mut self, signer: SolanaAddress) -> Result<(), Error> {
        if !self.members.contains(&signer) {
            return Err(Error::UnknownSigner {
                signer: signer.to_string(),
            });
        }
        if self.approvals.contains(&signer) {
            return Err(Error::DuplicateApproval);
        }
        self.approvals.push(signer);
        Ok(())
    }

    /// How many more distinct approvals are required.
    #[must_use]
    pub fn approvals_remaining(&self) -> usize {
        usize::from(self.threshold).saturating_sub(self.approvals.len())
    }

    /// Approvals collected so far.
    #[must_use]
    pub fn approvals(&self) -> &[SolanaAddress] {
        &self.approvals
    }

    /// Run the instruction if the threshold is met.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ThresholdNotMet`] when more approvals are required.
    pub fn execute(&self) -> Result<Receipt, Error> {
        let have = self.approvals.len();
        if have < usize::from(self.threshold) {
            return Err(Error::ThresholdNotMet {
                need: self.threshold,
                have,
            });
        }
        Ok(Receipt {
            instruction: self.instruction.clone(),
            approval_count: have,
        })
    }
}

/// Proof that `execute` ran. Still not a network transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// Instruction that passed the threshold.
    pub instruction: Instruction,
    /// Distinct approvals counted.
    pub approval_count: usize,
}

fn has_duplicate(addresses: &[SolanaAddress]) -> bool {
    let mut sorted = addresses.to_vec();
    sorted.sort_unstable();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

#[cfg(test)]
mod tests {
    use super::{Instruction, Multisig, Proposal};
    use crate::secret::SolanaAddress;

    fn address(byte: u8) -> SolanaAddress {
        SolanaAddress::from_verifying_bytes([byte; 32])
    }

    #[test]
    fn task_07_small_rust_approvals_remaining() {
        let vault = Multisig::new(vec![address(1), address(2), address(3)], 2).expect("2 of 3");
        let mut proposal = Proposal::open(
            &vault,
            Instruction::SendSol {
                to: address(9),
                lamports: 1,
            },
        )
        .expect("open");
        assert_eq!(proposal.approvals_remaining(), 2);
        proposal.approve(address(1)).expect("first");
        assert_eq!(proposal.approvals_remaining(), 1);
        assert!(proposal.execute().is_err());
    }

    #[test]
    fn task_07_medium_two_of_three() {
        let members = vec![address(1), address(2), address(3)];
        let vault = Multisig::new(members.clone(), 2).expect("vault");
        assert!(Multisig::new(members, 0).is_err());
        assert!(Multisig::new(vec![address(1), address(1)], 1).is_err());

        let mut proposal =
            Proposal::open(&vault, Instruction::ChangeThreshold { new_threshold: 3 })
                .expect("open");
        assert!(proposal.approve(address(9)).is_err());
        proposal.approve(address(1)).expect("one");
        assert!(proposal.approve(address(1)).is_err());
        proposal.approve(address(2)).expect("two");
        let receipt = proposal.execute().expect("threshold met");
        assert_eq!(receipt.approval_count, 2);
        assert_eq!(
            receipt.instruction,
            Instruction::ChangeThreshold { new_threshold: 3 }
        );
        assert!(Proposal::open(&vault, Instruction::ChangeThreshold { new_threshold: 4 }).is_err());
    }
}
