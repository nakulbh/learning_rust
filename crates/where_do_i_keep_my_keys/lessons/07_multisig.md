# 07 — Multisig

45 minutes. Class section: multisigs.

Open `src/multisig.rs`. The threshold policy lives in `src/custody.rs`.

## Idea

A multisig spends only after M of N members approve. On Solana the usual product is Squads. The vault is a program. The program holds the authority over the funds, stores the proposal, counts distinct signatures, and runs the instruction once the threshold is met.

This module is that state machine with no network. `Instruction::SendSol` records a destination and a lamport amount. It does not subtract a balance and it does not broadcast. `Instruction::ChangeThreshold` asks to change M for later proposals. The new threshold has to fit the current member list: at least 1, at most N. A change to 4 on a 3-member vault fails at `Proposal::open`.

`Multisig::new` rejects a threshold of 0, a threshold above the member count, and a repeated member. `approve` rejects an address that is not a member (`UnknownSigner`) and a second approval from the same member (`DuplicateApproval`). `execute` before M approvals returns `ThresholdNotMet { need, have }`. `approvals_remaining` is the gap.

`plan_custody(UseCase::TeamTreasury { signers })` picks a majority, not a fixed "2". Two members need 2. Three need 2. Four need 3. Five need 3.

## Predict

1. A 2-of-3 send: after one approval, what is `approvals_remaining`, and does `execute` succeed?
2. For 3 signers and for 5 signers, what threshold does `plan_custody` choose?
3. On a 2-of-3 vault, which of these fail: threshold 0, duplicate member, unknown signer, second approval from the same signer, `ChangeThreshold` to 4?

## Tasks

Small, Solana. Treasury policy. 3 signers become 2-of-3. 5 signers become 3-of-5.

```sh
cargo test -p where_do_i_keep_my_keys task_07_small_solana_treasury_is_a_majority
```

Small, Rust. Remaining count. A fresh 2-of-3 proposal needs 2. After one approval it needs 1, and `execute` still fails.

```sh
cargo test -p where_do_i_keep_my_keys task_07_small_rust_approvals_remaining
```

Medium. 2-of-3 change of threshold. Bad vaults fail. An outsider cannot approve. A duplicate approval fails. Two distinct members produce a `Receipt` with `approval_count == 2`. Raising the threshold to 4 is rejected.

```sh
cargo test -p where_do_i_keep_my_keys task_07_medium_two_of_three
```

Whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_07
```

## After the tests

The receipt is a Rust value. A Squads transaction would be the same shape of rule, enforced by the program, with real signatures checked on-chain. This lab stops at the rule.
