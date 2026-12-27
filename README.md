# widgets

Small desktop widgets for Windows and Linux. Each one is its own program.

| Widget | What it does |
|---|---|
| [brown-noise](brown-noise) | Plays brown noise from login, fading in slowly, with a spectrum display |

## Build

Install [Rust](https://rustup.rs). On Linux, also install the ALSA headers (`libasound2-dev` on Debian and Ubuntu, `alsa-lib-devel` on Fedora).

```
cargo build --release
```

The programs are in `target/release`.

## Check a change

```
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

## License

The code in this repository is under the [MIT License](LICENSE). The widgets are drawn with [self-egui](https://github.com/hazylua/rewind/tree/main/self-egui), which is free for noncommercial use only (PolyForm Noncommercial 1.0.0), so that limit also applies to the built programs.
