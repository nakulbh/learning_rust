# 03 — Mnemonics, seeds, keys

70 minutes. Class section: mnemonics, seeds, and private keys.

Open `src/secret.rs`.

## Idea

Three values get mixed up in conversation. They are different types here.

| Value | Type | Size | Who should see it |
| --- | --- | --- | --- |
| Phrase | `Phrase` | 12 or 24 words | The backup, not a log line |
| Seed | `Seed` | 64 bytes | The hot wallet, in memory |
| Account key | `SigningMaterial` | 32 bytes | The signer for one path |
| Address | `SolanaAddress` | 32 bytes, base58 in text | Anyone |
| Signature | `SignatureBytes` | 64 bytes | Anyone, after you meant to sign |

The phrase is a BIP-39 mnemonic. The last word is a checksum. Twelve copies of `abandon` do not checksum, so `Phrase::parse` fails. The published vector replaces the last word with `about`:

```text
abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
```

That constant is `BIP39_ZERO_ENTROPY_PHRASE`. It is public. Do not send funds to addresses derived from it.

`Phrase::to_seed("")` runs BIP-39's PBKDF2 with an empty passphrase (no 25th word) and returns 64 bytes. The same words with passphrase `TREZOR` return a different seed. A passphrase that is not ASCII returns `PassphraseNotAscii`. This lab skips Unicode normalization, so it refuses `café` rather than producing a seed that disagrees with other wallets.

`Debug` prints `<redacted>` for the phrase, the seed, and the account key. The words are available only from `Phrase::backup_words`, which you have to call on purpose. Neither `Phrase` nor `Seed` is `Clone`. `ZeroizeOnDrop` clears the seed and the account key when those values drop.

A move copies the bytes to the new owner and does not run `Drop` on the source. The cleared bytes are the ones that drop. Treat a moved seed as still sensitive until the final owner drops.

Solana then takes that 64-byte seed through SLIP-0010 (lesson 01) and keeps 32 bytes as the ed25519 seed. The verifying key of that seed is the address. Signing uses `ed25519_dalek`. The signature verifies against the address and the exact message bytes.

## Predict

1. Does the twelve-`abandon` string parse?
2. Does `format!("{phrase:?}")` contain the word `abandon`?
3. How long is the empty-passphrase seed, and does `TREZOR` change it?
4. After signing `b"lab message"` with a test key, does `Debug` of the key contain the byte pattern `070707`?

## Tasks

Small, Rust. Checksum word. Twelve copies of `abandon` fail to parse. The next test is the one that parses the published vector and checks `word_count() == 12`.

```sh
cargo test -p where_do_i_keep_my_keys task_03_small_rust_checksum_word
```

Small, Rust. Redacted debug. The word count is visible. The words are not.

```sh
cargo test -p where_do_i_keep_my_keys task_03_small_rust_debug_redacts_the_phrase
```

Small, Solana. The empty-passphrase seed is 64 bytes and matches the published BIP-39 vector (it starts with `5eb00bbd`). The test compares the bytes in memory. Do not print them.

```sh
cargo test -p where_do_i_keep_my_keys task_03_small_solana_seed_is_64_bytes
```

Small, Solana. Passphrase `TREZOR` changes the seed. `café` is an error.

```sh
cargo test -p where_do_i_keep_my_keys task_03_small_solana_passphrase_changes_the_seed
```

Medium. Sign and verify a fixed message with a fixed 32-byte test key (not the phrase). The round trip succeeds. `Debug` of the key and of the signature does not show the raw key bytes.

```sh
cargo test -p where_do_i_keep_my_keys task_03_medium_sign_round_trip_does_not_debug_the_key
```

Whole lesson:

```sh
cargo test -p where_do_i_keep_my_keys task_03
```

## After the tests

`SigningMaterial::sign` is `pub(crate)`. A unit test inside the crate can sign. `tests/day_one.rs` cannot call it. That split is the lesson: verification is public, production of a signature stays next to the key.
