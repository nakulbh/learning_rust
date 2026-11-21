# 02 — Beyond one coin

25 minutes. Class section: Ethereum, smart contracts, and chains that do one job.

Open `src/boundary.rs`. Search for `ChainJob`.

## Idea

A Bitcoin-style chain tracks one native asset. Transfers of that asset are the protocol. A token, a stablecoin, an exchange, or a lending market does not fit inside that single job.

Ethereum's move, which Solana shares, is to keep those extra jobs as programs on the same chain. On Solana the program is usually written in Rust. The chain still tracks SOL. USDC, a swap, and a borrow are programs that the chain runs when someone submits a transaction.

`ChainJob` lists five jobs. `fits_on_single_asset_chain` is true only for `NativeCoin`. `where_the_rules_run` returns one sentence: either the chain tracks the coin, or the job is a Solana program.

You are not writing a program today. You are naming where the rules live, because the next lessons ask who is allowed to sign a transaction that calls those rules.

## Predict

For each variant of `ChainJob`, answer two questions before you run anything:

- Does it fit on a one-asset chain?
- Where do the rules run?

## Tasks

Small, Rust. The match is exhaustive. Only `NativeCoin` fits.

```sh
cargo test -p where_do_i_keep_my_keys task_02_small_rust_programs_cover_the_other_jobs
```

Small, Solana. The other four jobs share one answer: a Solana program, usually written in Rust.

```sh
cargo test -p where_do_i_keep_my_keys task_02_small_solana_programs_are_rust
```

Medium. In a notebook, write the five jobs and the sentence `where_the_rules_run` gives each one. Then check yourself against the function. There is no third test: the two small tests are the check, and the writing is the medium task. If your sentence for `Exchange` mentions a website instead of a program, read the function again.

```sh
cargo test -p where_do_i_keep_my_keys task_02
```

## After the tests

A program still needs a signature from somewhere. Lesson 04 names the three layers around that program. Lesson 05 is the layer that holds the key.
