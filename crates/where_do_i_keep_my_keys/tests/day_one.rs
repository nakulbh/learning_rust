//! The day, end to end, through the public API only.

use where_do_i_keep_my_keys::BIP39_ZERO_ENTROPY_PHRASE;
use where_do_i_keep_my_keys::boundary::{
    BrowserPage, ChainJob, Cluster, Extension, HotWallet, MainnetAck, SignRequest,
    fits_on_single_asset_chain, solana_dapp_layers,
};
use where_do_i_keep_my_keys::custody::{CustodyPlan, HardwareWallet, UseCase, plan_custody};
use where_do_i_keep_my_keys::hd::{AccountIndex, derive_addresses, parse_solana_path};
use where_do_i_keep_my_keys::multisig::{Instruction, Multisig, Proposal};
use where_do_i_keep_my_keys::rpc::{Lamports, balance_request, build_portfolio, parse_balance};
use where_do_i_keep_my_keys::secret::Phrase;

#[test]
fn the_day_stays_on_public_data() {
    assert!(!fits_on_single_asset_chain(ChainJob::Exchange));
    assert!(solana_dapp_layers().program.contains("Rust"));

    let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("vector");
    assert!(!format!("{phrase:?}").contains("abandon"));
    let seed = phrase.to_seed("").expect("seed");
    let addresses = derive_addresses(&seed, 4).expect("accounts");
    assert_eq!(addresses.len(), 4);

    let wallet = HotWallet::from_phrase(&phrase).expect("wallet");
    assert!(!format!("{wallet:?}").contains("5eb00bbd"));
    let first = AccountIndex::new(0).expect("index");
    assert_eq!(parse_solana_path(&first.path()).expect("path"), first);
    assert_eq!(wallet.address(first).expect("address"), addresses[0]);

    let watched = wallet
        .watch(&[first, AccountIndex::new(1).expect("one")])
        .expect("watch");
    let rows = [
        (watched.addresses()[0], Lamports::new(2_000_000_000)),
        (watched.addresses()[1], Lamports::new(500_000_000)),
    ];
    let portfolio = build_portfolio(watched.addresses(), &rows, &[]).expect("portfolio");
    assert_eq!(
        portfolio.total_sol().expect("sum").format_sol(),
        "2.500000000"
    );
    let request_body = balance_request(&addresses[0], 1);
    assert!(request_body.contains("getBalance"));
    let parsed = parse_balance(
        r#"{"jsonrpc":"2.0","result":{"context":{"slot":1},"value":2000000000},"id":1}"#,
    )
    .expect("parse");
    assert_eq!(parsed, rows[0].1);

    let extension = Extension::new(wallet).unlock_for_lab();
    let request = BrowserPage::new("lab-dex")
        .swap_request(first)
        .expect("swap");
    let preview = extension.preview(&request).expect("preview");
    assert_eq!(preview.cluster(), Cluster::Devnet);
    let approved = extension.confirm(preview).expect("confirm");
    approved.verify(request.message()).expect("verified");

    assert!(
        SignRequest::new(
            Cluster::Mainnet,
            "lab-dex",
            first,
            "send",
            b"mainnet-bytes".to_vec(),
            None
        )
        .is_err()
    );
    assert!(
        SignRequest::new(
            Cluster::Mainnet,
            "lab-dex",
            first,
            "send",
            b"mainnet-bytes".to_vec(),
            Some(MainnetAck::acknowledge())
        )
        .is_ok()
    );

    let device = HardwareWallet::watch(addresses[0]);
    assert_eq!(device.address(), addresses[0]);
    assert_eq!(
        plan_custody(UseCase::LongTermSavings).expect("plan"),
        CustodyPlan::Hardware
    );
    assert_eq!(
        plan_custody(UseCase::TeamTreasury { signers: 3 }).expect("plan"),
        CustodyPlan::Multisig {
            threshold: 2,
            signers: 3
        }
    );

    let vault = Multisig::new(vec![addresses[0], addresses[1], addresses[2]], 2).expect("vault");
    let mut proposal = Proposal::open(
        &vault,
        Instruction::SendSol {
            to: addresses[3],
            lamports: 1,
        },
    )
    .expect("proposal");
    proposal.approve(addresses[0]).expect("one");
    assert!(proposal.execute().is_err());
    proposal.approve(addresses[1]).expect("two");
    assert_eq!(proposal.execute().expect("done").approval_count, 2);
}
