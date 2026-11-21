# Day plan

Class 2 asks one question: where is the private key allowed to live?

Work the lessons in order. Each one has a short idea, then Rust tasks and Solana tasks. Small tasks are a few minutes. Medium tasks are the ones where you have to hold two ideas at once (a path and an address, a summary and the signed bytes, a missing RPC row and a zero balance).

The functions are already solved. `cargo test` stays green so you can check a prediction immediately. Read the idea, write your prediction down, run the named test, then open the file and see why the assertion holds. To redo a function from scratch, copy it aside, replace the body with `todo!()`, and restore the original with git before you move on. Leave no `todo!()` in the tree.

## Clock

| Block | Lesson | Minutes |
| --- | --- | ---: |
| 1 | [01 HD wallets](01_hd_wallets.md) | 35 |
| 2 | [02 Beyond one coin](02_beyond_one_coin.md) | 25 |
| 3 | [03 Mnemonics, seeds, keys](03_mnemonics_seeds_keys.md) | 70 |
| | Break | 15 |
| 4 | [04 Dapps](04_dapps.md) | 30 |
| 5 | [05 Wallet extensions](05_wallet_extensions.md) | 50 |
| | Lunch | 45 |
| 6 | [06 Hardware and trust](06_hardware_and_trust.md) | 35 |
| 7 | [07 Multisig](07_multisig.md) | 45 |
| 8 | [08 RPCs](08_rpcs.md) | 40 |
| 9 | [09 Read-only wallet](09_read_only_wallet.md) | 50 |
| 10 | [10 Bonus](10_bonus.md) (optional) | 20 |

Core day: about 6 hours 20 minutes of work, plus a 15-minute break and lunch. Stop after lesson 09 if you are out of time. Lesson 10 is a vocabulary pass, not a build.

## Class sections, mapped

The Notion page has twelve sections. They land on ten lessons:

| Class section | Lesson |
| --- | --- |
| HD wallets | 01 |
| Ethereum and smart contracts, next to Bitcoin-style chains | 02 |
| Mnemonics, seeds, private keys | 03 |
| What dapps are, and how one is put together | 04 |
| Wallet extensions | 05 |
| Hardware wallets | 06 |
| Multisigs | 07 |
| RPCs | 08 |
| Assignment: read-only web wallet | 09, as a Rust watch-only model |
| Assignment: wallet extension | 05, as a type-state boundary |
| Bonus: stablecoins, mixers, bridges | 10 |

## Commands

From the workspace root:

```sh
cargo test -p where_do_i_keep_my_keys task_01
cargo test -p where_do_i_keep_my_keys
cargo run -p where_do_i_keep_my_keys --example day_tour
```

`day_tour` prints four public addresses from the published BIP-39 test vector, a devnet preview, and four custody plans. It does not print the phrase, the seed, or signature bytes.

The capstone is `tests/day_one.rs`, test `the_day_stays_on_public_data`. Run it after lesson 09:

```sh
cargo test -p where_do_i_keep_my_keys --test day_one
```

## Rules for the whole day

- The only phrase in the crate is `BIP39_ZERO_ENTROPY_PHRASE`. It is a public test vector. Do not send funds to any address derived from it.
- Do not generate a new phrase in a terminal. Scrollback keeps what you print.
- Do not add a `reqwest` call, a keypair file, or a transaction sender.
- `Debug` of a phrase or seed is `<redacted>`. The words come back only from `Phrase::backup_words`.
- A website, a Chrome extension, a SOL transfer, and a live swap are later projects. Today you model the boundary those projects have to respect.
