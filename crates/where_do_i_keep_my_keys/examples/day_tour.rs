//! Walk the public half of the lab.
//!
//! Prints addresses and a custody plan. Does not print the phrase, the seed,
//! or the signature bytes.

use where_do_i_keep_my_keys::boundary::{BrowserPage, Cluster, Extension, HotWallet};
use where_do_i_keep_my_keys::custody::{UseCase, plan_custody};
use where_do_i_keep_my_keys::hd::{AccountIndex, derive_addresses};
use where_do_i_keep_my_keys::secret::Phrase;
use where_do_i_keep_my_keys::{BIP39_ZERO_ENTROPY_PHRASE, Error};

fn main() -> Result<(), Error> {
    let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE)?;
    let seed = phrase.to_seed("")?;
    println!("BIP-39 published test vector. Public addresses only.");
    for (index, address) in derive_addresses(&seed, 4)?.into_iter().enumerate() {
        println!("  account {index}: {address}");
    }
    drop(seed);

    let wallet = HotWallet::from_phrase(&phrase)?;
    drop(phrase);
    let extension = Extension::new(wallet).unlock_for_lab();
    let account = AccountIndex::new(0)?;
    let request = BrowserPage::new("lab-dex").swap_request(account)?;
    let preview = extension.preview(&request)?;
    println!(
        "preview: {} wants \"{}\" on {} from {}",
        preview.dapp(),
        preview.summary(),
        preview.cluster(),
        preview.address()
    );
    let approved = extension.confirm(preview)?;
    approved.verify(request.message())?;
    println!(
        "signed the lab bytes on {}, verified for {}",
        approved.cluster(),
        approved.address()
    );

    let plans = [
        UseCase::ReadOnlyView,
        UseCase::DailyDevnet,
        UseCase::LongTermSavings,
        UseCase::TeamTreasury { signers: 3 },
    ];
    for use_case in plans {
        println!("  {use_case:?} -> {:?}", plan_custody(use_case)?);
    }
    println!("lab pages default to {}", Cluster::Devnet);
    Ok(())
}
