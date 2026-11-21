# 10 — Bonus

20 minutes, optional. Class section: stablecoins, mixers, and bridges.

Open `src/bonus.rs`.

## Idea

The bonus list is three products that look like new mechanisms. Each one still has a key somewhere.

A stablecoin is a token plus a peg. The keys that can mint or freeze it are a treasury problem. You already have a type for that: `TeamTreasury` and `Multisig`. The USDC mint string in lesson 08 is only an address. It does not grant mint authority.

A mixer makes the easy public link between a deposit and a withdrawal harder to follow. The secret that can spend the withdrawal is still a key you have to keep. This lesson does not describe a deposit, a note, or a withdrawal procedure. The custody sentence is the whole task.

A bridge locks an asset on one chain and represents it on another. Who can unlock the locked side, or sign the representation on the far side, is the custody question. A bridge is often a multisig or a program with an upgrade key. Both are places a key lives.

`custody_note` returns one sentence per `BonusTopic`. The test checks three words: `mint`, `key`, and `unlock`.

## Predict

For each topic, finish this sentence before you open the match: "The key that matters is the key that can _____."

## Tasks

One bonus test covers all three sentences.

```sh
cargo test -p where_do_i_keep_my_keys task_10_bonus_each_topic_is_a_custody_question
```

Medium, on paper. Pick a custody plan from lesson 06 for each topic:

- Stablecoin mint authority: `TeamTreasury` with a majority, not a hot extension.
- Mixer spend secret: same backup rules as any other key. A hardware device if losing it means losing the withdrawal.
- Bridge unlock: `TeamTreasury` or `Hardware`, and name which single vendor you would be trusting if you picked only one.

There is no second test. If your plan for the mint key is `HotExtensionDevnetOnly`, read `plan_custody` again. That plan is for experiments.

## Stop

You are done for the day when lesson 09's integration test is green and lesson 10's three sentences make sense. A website, an extension package, a SOL transfer, and a swap are later projects. They should call the types you already have, not grow a second place where the seed can leak.
