# 09 — Read-only wallet

50 minutes. Class section: the read-only wallet assignment.

Open `src/boundary.rs` at `ReadOnlyWallet`, then `build_portfolio` in `src/rpc.rs`.

## Idea

The class assignment is a website that shows addresses and balances and cannot sign. Today that product is two types.

`HotWallet::watch` derives addresses from the seed and returns a `ReadOnlyWallet`. The watch-only value stores those addresses and nothing else. `Debug` does not contain `Seed` and does not need a redaction marker, because there is nothing secret in it. An empty list is `EmptyWatchlist`. A repeated address is `DuplicateAddress`.

`build_portfolio` takes the watched addresses, SOL rows, and token rows. Every watched address needs a SOL row. A missing row is `Error::MissingBalance`, and the error text contains the address. It does not format as `0.000000000`. Zero lamports, when a row is actually present, are a real balance. A failed lookup is a different fact.

`Portfolio::total_sol` adds with `checked_add`. Overflow is `Error::Overflow`.

This is the capstone block. After the two lesson tests, run the integration test and the example. The integration test uses only the public API: chain jobs, redacted debug, four addresses, a watch list whose balances total `2.500000000` SOL, a `getBalance` parse, a devnet confirm, a mainnet refusal, a hardware watch, the four custody plans, and a 2-of-3 execute.

## Predict

1. Does `Debug` of a `ReadOnlyWallet` contain the word `Seed`?
2. If the watch list has address A and the RPC rows only have address B, is the portfolio total zero or an error?

## Tasks

Small, Rust. Watch one derived address. The debug text has no seed.

```sh
cargo test -p where_do_i_keep_my_keys task_09_small_rust_read_only_has_addresses_only
```

Medium, Solana. A missing balance row is an error that names the address and does not look like zero SOL. Two present rows of 1000 and 2000 lamports total 3000. An empty watch list is an error.

```sh
cargo test -p where_do_i_keep_my_keys task_09_medium_missing_rpc_is_not_zero
```

Whole lesson, then the day:

```sh
cargo test -p where_do_i_keep_my_keys task_09
cargo test -p where_do_i_keep_my_keys --test day_one
cargo run -p where_do_i_keep_my_keys --example day_tour
```

Read the example output. You should see four base58 addresses, a devnet preview for account 0, four custody plans, and the line `lab pages default to devnet`. You should not see the word `abandon` or the seed prefix `5eb00bbd`.

## After the tests

The website from the assignment would call the same RPC and render `ReadOnlyWallet::addresses`. It would still have no path to `confirm`. That is the feature.
