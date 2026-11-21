# where_do_i_keep_my_keys

One-day lab for Class 2, "Where do I keep my private keys?"

The class page is the source of the topics:

<https://petal-estimate-4e9.notion.site/Class-2-Where-do-I-keep-my-private-keys-2f37dfd10735808a8ac8fb0e1b08928f>

The lessons are original notes plus small and medium tasks. They follow that outline. They do not paste the class text.

## Start here

Open [`lessons/README.md`](lessons/README.md) and follow the clock. About six and a half hours of work, plus breaks. The bonus lesson is optional.

```sh
cargo test -p where_do_i_keep_my_keys
cargo run -p where_do_i_keep_my_keys --example day_tour
```

Run one lesson's tests with a filter, for example:

```sh
cargo test -p where_do_i_keep_my_keys task_01
```

## What you build today

A Rust model of the custody question: one phrase, many Solana addresses, and a type for each place a key is allowed to live.

| Place | Type | What it stores |
| --- | --- | --- |
| Paper backup | `secret::Phrase` | Words. The hot wallet does not need to keep them. |
| Hot extension | `boundary::Extension<Locked \| Unlocked>` | A seed, only inside the extension type. |
| Watch-only | `boundary::ReadOnlyWallet` | Addresses. |
| Hardware | `custody::HardwareWallet` | An address. The signature arrives from outside the process. |
| Team vault | `multisig::Multisig` | Member addresses and a threshold. The program would hold authority. |

## Lab rules

`BIP39_ZERO_ENTROPY_PHRASE` is a published BIP-39 test vector (16 zero entropy bytes). Every address derived from it is public. Do not send funds to those addresses.

This crate does not write a key to disk, open a socket, generate a fresh phrase, or build a transaction to broadcast. `Debug` on a phrase or a seed prints `<redacted>`.

## Out of scope for today

The class assignments ask for a website and a browser extension, and later classes send SOL and swap. Those are larger than one day. This crate models the same ideas in Rust:

- Assignment 1 (read-only wallet) is `ReadOnlyWallet` plus a parsed `getBalance` portfolio.
- Assignment 2 (wallet extension) is the `Locked` / `Unlocked` type state and the preview-then-confirm boundary.
- A swap is a `SignRequest` whose summary text and signed bytes are different values. Nothing is submitted.

## Layout

| Path | Role |
| --- | --- |
| `src/hd.rs` | One backup, many accounts. Solana path `m/44'/501'/account'/0'`. |
| `src/secret.rs` | Phrase, 64-byte seed, 32-byte account key, address, signature. |
| `src/boundary.rs` | Dapp request, extension type state, read-only wallet, chain jobs. |
| `src/custody.rs` | Which place fits which job. Hardware wallet that cannot sign locally. |
| `src/multisig.rs` | M-of-N proposal state machine. |
| `src/rpc.rs` | `getBalance` JSON and lamport formatting. No network. |
| `src/bonus.rs` | Stablecoin, mixer, and bridge as custody questions. |
| `examples/day_tour.rs` | Prints four public addresses and a devnet preview. |
| `tests/day_one.rs` | Capstone through the public API. |
| `lessons/` | The day's reading. |
