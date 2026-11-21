# 08 — RPCs

40 minutes. Class section: RPCs.

Open `src/rpc.rs`.

## Idea

An RPC node is the API in front of a Solana validator. Wallets call it to read state and, outside this lab, to send a signed transaction. The common method for a SOL balance is JSON-RPC `getBalance`.

The Rust function is `balance_request`, not `get_balance`. In Rust a `get_` prefix means a getter. The JSON method string is still `"getBalance"`, because that is what the cluster expects.

1 SOL is `1_000_000_000` lamports. `Lamports` is a newtype around `u64`. `format_sol` prints a fixed 9-digit fraction with integer division: `1_500_000_000` is `1.500000000`, `1` is `0.000000001`, `0` is `0.000000000`. There is no `f64`. Token amounts use `format_units`. USDC has 6 decimals, so `1_500_000` raw units format as `1.500000`. Decimals above 18 are `BadDecimals`. Zero decimals print an integer with no dot.

The class slide uses this address, which decodes as 32 bytes:

```text
4QnxZ8oZJjBQ6wVydfcWRRXh6jWCzsyB2NDC27q8R75q
```

`balance_request` puts that base58 text in `params` and sets `"jsonrpc":"2.0"`. `parse_balance` reads `result.value` from a success body. A body with an `error` object is `BadRpc`. A fixture value of `1500000000` formats as `1.500000000` SOL.

Token balances in the lab are a small JSON object: owner, mint, amount, decimals. The mainnet USDC mint used as a public fixture is `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`. Parsing it does not contact the network. This crate has no HTTP client.

## Predict

1. What string does `Lamports::new(1).format_sol()` return?
2. Which keys appear in the `getBalance` JSON for the class address?
3. What does `parse_balance` do with a JSON-RPC error object?

## Tasks

Small, Rust. Integer formatting for SOL and for a 6-decimal token. 19 decimals fail.

```sh
cargo test -p where_do_i_keep_my_keys task_08_small_rust_lamports_are_not_floats
```

Small, Solana. The request body contains `getBalance`, the class address, and `"jsonrpc":"2.0"`.

```sh
cargo test -p where_do_i_keep_my_keys task_08_small_solana_balance_request_shape
```

Medium. Parse a success body into 1.5 SOL. Parse an error body into `Err`. Parse a USDC-shaped token row of `1500000` raw units into `1.500000`.

```sh
cargo test -p where_do_i_keep_my_keys task_08_medium_parse_sol_and_token
```

Whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_08
```

## After the tests

A balance you failed to fetch is not the number zero. Lesson 09 builds a portfolio that treats a missing row as an error.
