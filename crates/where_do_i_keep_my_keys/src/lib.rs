//! One-day lab: where do I keep a Solana private key?
//!
//! The class walks from one seed to many accounts, then asks who is allowed
//! to sign: a browser extension, a hardware device, or a multisig. The worked
//! functions are the answers. The tests named `task_*` are the exercises.
//!
//! # Lab rules
//!
//! - [`BIP39_ZERO_ENTROPY_PHRASE`] is a published test vector. Do not send
//!   funds to any address derived from it.
//! - Nothing here writes a key to disk, opens a socket, or builds a browser
//!   extension.
//! - [`Debug`](core::fmt::Debug) on a phrase or a seed prints `<redacted>`.
//!   The words only come back from [`secret::Phrase::backup_words`].
//!
//! Start with `lessons/README.md`.

pub mod bonus;
pub mod boundary;
pub mod custody;
pub mod error;
pub mod hd;
pub mod multisig;
pub mod rpc;
pub mod secret;

pub use error::Error;
pub use secret::BIP39_ZERO_ENTROPY_PHRASE;
