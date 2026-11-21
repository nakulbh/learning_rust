# 01 — HD wallets

35 minutes. Class section: HD wallets.

Open `src/hd.rs`.

## Idea

A loose private key is one account. Four loose keys are four secrets you can lose. A hierarchical deterministic wallet keeps one secret and derives the accounts from it.

Solana's common derivation is SLIP-0010 on ed25519. The path looks like this:

```text
m / 44' / 501' / account' / 0'
```

`44` is the BIP-44 purpose. `501` is Solana's coin type. `account` picks which account. The last `0'` is the external chain. Every step carries a `'`, which means hardened. Ed25519 cannot derive a child key from a parent public key, so a soft (unhardened) step is refused.

Ethereum's coin type is `60` and it uses a different curve. Bitcoin's coin type is `0` and its usual path has an unhardened change index. Both shapes fail `parse_solana_path` on purpose.

The lab will derive at most `MAX_LAB_ACCOUNTS` (8) addresses in one call. A single `AccountIndex` can still be larger than 8, as long as it fits in 31 bits. Hardened indexes stop at `2^31 - 1`.

## Predict

1. `loose_key_backup(4).secrets` and `hd_backup().secrets`.
2. Which of these paths parse: `m/44'/501'/3'/0'`, `m/44'/501'/0'/0`, `m/44'/60'/0'/0'`, `m/44'/0'/0'/0/0`, `m/44'/501'/0'/0'/1'`.
3. Four accounts from one seed: are they equal on a second derivation, and are they four distinct base58 strings?

## Tasks

Small, Rust. One backup versus N backups. `BackupSize` is a newtype so a raw `u32` is not silently "number of secrets" in one place and "account index" in another.

```sh
cargo test -p where_do_i_keep_my_keys task_01_small_rust_one_backup
```

Small, Solana. Path shape. Hardened Solana path in, Ethereum and Bitcoin shapes out.

```sh
cargo test -p where_do_i_keep_my_keys task_01_small_solana_path_shape
```

Medium. Four accounts from the published phrase, empty passphrase. The test pins the base58 strings produced by this crate's pipeline (BIP-39 seed, SLIP-0010 ed25519, dalek verifying key). Account 0 is `HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk`. A ninth address in one batch is an error. These addresses are public. Do not send funds to them.

```sh
cargo test -p where_do_i_keep_my_keys task_01_medium_four_accounts_from_one_seed
```

Or run the whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_01
```

## After the tests

Read `parse_solana_path` and `derive_addresses`. Notice `derive_material` is `pub(crate)`: integration tests and the example can ask for addresses, and they cannot ask for the 32-byte account key.
