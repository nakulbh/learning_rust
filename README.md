# Learning Rust

A collection of small Rust projects, each in its own crate under `crates/`.

## Adding a new learning project

```sh
cargo new crates/my_project --name my_project
```

Then add it to `Cargo.toml` under `[workspace].members`.

## Crates

`where_do_i_keep_my_keys` is a one-day lab on Solana key custody. The schedule is `crates/where_do_i_keep_my_keys/lessons/README.md`.

## Common commands (run from repo root)

```sh
cargo build            # build all crates
cargo run -p hello_world   # run one crate
cargo test -p guessing_game  # test one crate
```

