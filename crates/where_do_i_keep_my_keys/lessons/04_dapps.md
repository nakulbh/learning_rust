# 04 — Dapps

30 minutes. Class sections: what a dapp is, and what you need to create one.

Open `src/boundary.rs`. Search for `DappLayers` and `BrowserPage`.

## Idea

A Solana dapp in this class is three layers:

| Layer | In this crate | Holds the seed? |
| --- | --- | --- |
| Program | `DappLayers.program` | No. It holds accounts and rules. |
| Client | `DappLayers.client` | No. It builds instructions. |
| Frontend | `DappLayers.frontend` | No. It asks a wallet to sign. |

Two more pieces sit beside those layers. A wallet extension (lesson 05) is the process that actually has the key. An RPC (lesson 08) is how the client reads balances and, in a later project, submits a signed transaction. The page can build a `SignRequest`. The page type has no seed field.

`solana_dapp_layers` returns those three sentences. `BrowserPage::swap_request` builds a devnet request whose summary is `swap 1 SOL for USDC` and whose message bytes are `b"lab-swap-v1"`. That gap is deliberate. Lesson 05 tests it. Today, notice that the page constructs the request and never receives a `Phrase` or a `Seed`.

Creating a real dapp also means choosing a cluster. Lab requests default to devnet. Mainnet requires `MainnetAck`, which has no `Default` impl. You call `MainnetAck::acknowledge()` on purpose.

## Predict

What are the three strings inside `solana_dapp_layers()`? Which of them is allowed to store a seed?

## Tasks

Small, Solana. The three layers. The program line mentions Rust. The frontend line mentions a wallet. None of the strings mention a seed.

```sh
cargo test -p where_do_i_keep_my_keys task_04_small_solana_three_layers
```

Small, Rust. `BrowserPage` is `Copy` and holds a `&'static str` name. Open the struct and confirm there is no key field. Then open `SignRequest::new` and list the two errors it returns: `EmptySignRequest` and `MainnetRefused`. That reading is the Rust task. The behavior is checked again in lesson 05.

Medium. On paper, name the five pieces a dapp needs before a user can do anything: program, client, frontend, wallet, RPC. Mark which piece is allowed to see the seed (the wallet, and only while it is unlocked). Check the program and frontend strings against `solana_dapp_layers`.

```sh
cargo test -p where_do_i_keep_my_keys task_04
```

## After the tests

The class assignment that says "build the extension" is lesson 05's types, not a Chrome package. The assignment that says "build the website" is lesson 09's watch-only portfolio.
