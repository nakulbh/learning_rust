# 06 — Hardware and trust

35 minutes. Class section: hardware wallets.

Open `src/custody.rs`.

## Idea

A hot extension is software on a machine that also runs a browser. A hardware wallet moves the seed onto a device. The extension, or this lab, stores the address the device showed. `HardwareWallet` has no `from_phrase`. `watch` takes a `SolanaAddress`.

`stage` builds a `PendingOnDevice` from a `SignRequest`. That value holds the address, the cluster, and the summary. It does not hold a seed. `accept_device_signature` checks the returned bytes against the watched address and the message. A bad signature is `Error::BadSignature`. The approved value is built only after verification.

The test helper `sign_outside_the_process` stands in for the secure element. It is `#[cfg(test)]` and it is the only place in this file that touches a phrase. The `HardwareWallet` value never stores that phrase. The unit test can do this because `derive_material` and `SigningMaterial::sign` are `pub(crate)`. The integration test cannot.

Trust does not disappear. You still trust the device vendor, and if you generated the phrase on a laptop you trusted that operating system. The class's next step is lesson 07: no single key and no single vendor.

`plan_custody` is the lookup table for the day:

| Use case | Plan |
| --- | --- |
| `ReadOnlyView` | `NoKeyOnThisMachine` |
| `DailyDevnet` | `HotExtensionDevnetOnly` |
| `LongTermSavings` | `Hardware` |
| `TeamTreasury { signers }` | Majority multisig, and `signers` must be at least 2 |

Majority is `signers / 2 + 1`. Three signers need 2. Five need 3. Four need 3. One signer is `Error::BadThreshold`.

## Predict

1. What plan does each of the four use cases produce? What happens with `TeamTreasury { signers: 1 }`?
2. Can `HardwareWallet` verify a signature it did not create?

## Tasks

Small, Rust. The four plans, plus a one-signer treasury rejected.

```sh
cargo test -p where_do_i_keep_my_keys task_06_small_rust_plans
```

Medium, Solana. Derive account 0 outside the wallet, stage a devnet "send 1 SOL" request, accept the external signature, and verify it. `Debug` of the device is not redacted, and it does not contain the phrase. The value only has an address.

```sh
cargo test -p where_do_i_keep_my_keys task_06_medium_hardware_verifies_a_signature_it_did_not_create
```

Whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_06
```

## After the tests

Read `sign_outside_the_process` and notice the phrase is an argument, not a field. Then look at `plan_custody`'s treasury arm before lesson 07. The threshold formula is the policy. The proposal state machine is the next file.
