# Learning Rust

A collection of small Rust projects, each in its own crate under `crates/`.

## Adding a new learning project

```sh
cargo new crates/my_project --name my_project
```

Then add it to `Cargo.toml` under `[workspace].members`.

## Common commands (run from repo root)

```sh
cargo build            # build all crates
cargo run -p hello_world   # run one crate
cargo test -p guessing_game  # test one crate
```

## Git setup

```sh
echo "# learning_rust" >> README.md
git init
git add README.md
git commit -m "first commit"
git branch -M main
git remote add origin https://github.com/nakulbh/learning_rust.git
git push -u origin main
```
