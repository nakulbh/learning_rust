# 05 — Wallet extensions

50 minutes. Class sections: wallet extensions, and the extension assignment.

Open `src/boundary.rs`. Start at `Extension`.

## Idea

A browser extension keeps keys in the extension process. The page does not receive the seed. The page sends a request. The extension shows a preview. The human confirms or rejects. Signing happens in the extension.

This lab models that with types instead of a Chrome package.

`Extension<Locked>` can be constructed and unlocked. It has no `preview` and no `confirm`. `unlock_for_lab` consumes `self` and returns `Extension<Unlocked>`. Both states cannot exist at once, because the seed moved. There is no password KDF here. A real extension would store a slow hash (`scrypt` or `argon2`) and would not store the phrase. Today's point is the state change, not a toy hash presented as secure.

`confirm` takes `Preview` by value. The same preview value cannot be confirmed twice. `reject_preview` also takes the preview by value and returns `Error::Rejected`. Dropping the preview is the reject path. Clippy would rather take `&Preview`. The allow on those functions is there because the move is the design.

What the human reads and what gets signed are different fields. `Preview::summary` is text. `SignRequest::message` is bytes. A real wallet decodes a transaction into that summary. If you sign the summary string, you signed the wrong thing.

`HotWallet::from_phrase` keeps the seed and drops the need for the phrase inside the hot process. `Debug` of the wallet redacts the seed. The example phrase's seed starts with the public hex `5eb00bbd`; that prefix must not show up in `Debug`.

`SignRequest::new` refuses mainnet unless you pass `Some(MainnetAck::acknowledge())`. Devnet does not need that value. Empty dapp name, empty summary, or empty message is `EmptySignRequest`.

The class mentions the Slope wallet incident (2022): an extension is still software you chose to trust. Lesson 06 is what you do when that trust is too much for the funds.

## Predict

1. Does `SignRequest::new(Cluster::Mainnet, ..., None)` succeed?
2. Is `preview.summary()` equal to the signed message bytes interpreted as text?
3. What does `reject_preview` return, and does it produce an `ApprovedSignature`?

## Tasks

Small, Rust. Mainnet without an acknowledgement fails. Mainnet with `MainnetAck::acknowledge()` succeeds. An empty dapp name fails. The constructor also rejects an empty summary or an empty message; this test covers the empty name.

```sh
cargo test -p where_do_i_keep_my_keys task_05_small_rust_mainnet_needs_an_ack
```

Small, Solana. Build the lab swap through `BrowserPage`. The summary is `swap 1 SOL for USDC`. The signed bytes are `b"lab-swap-v1"`. Confirming verifies. `Debug` of the unlocked extension does not contain `abandon`.

```sh
cargo test -p where_do_i_keep_my_keys task_05_small_solana_summary_is_not_the_signed_bytes
```

Medium. Reject the preview. The result is `Error::Rejected`. There is no signature to verify.

```sh
cargo test -p where_do_i_keep_my_keys task_05_medium_reject_does_not_sign
```

Whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_05
```

Then run the tour and read only the preview line:

```sh
cargo run -p where_do_i_keep_my_keys --example day_tour
```

## After the tests

Try, in your head, to call `confirm` on `Extension<Locked>`. It is not a method on that impl. The compiler is the lock screen.
