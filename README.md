# widgets

Small desktop widgets, mainly for Windows. Each one is its own program.

| Widget | What it does |
|---|---|
| [poe-tools](poe-tools) | Lists the items you copy in Path of Exile 2, and plays a tune when a buff starts or runs out. Windows only, and no download yet |
| [undertone](undertone) | Plays background noise from login, fading in slowly, with a spectrum display |

## Download

The [releases](https://github.com/hazylua/widgets/releases) have an installer and a portable version of undertone for Windows, and a build for Linux.

## Build

Install [Rust](https://rustup.rs). On Linux, also install the ALSA headers (`libasound2-dev` on Debian and Ubuntu, `alsa-lib-devel` on Fedora).

```
cargo build --release
```

The programs are in `target/release`. poe-tools also needs Python, see [its setup](poe-tools#setup).

## Check a change

```
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

## Release

A push to `main` publishes undertone when the version in its `Cargo.toml` has no release yet.

## License

The code in this repository is under the [MIT License](LICENSE). The widgets are drawn with [self-egui](https://github.com/hazylua/rewind/tree/main/self-egui), which is free for noncommercial use only (PolyForm Noncommercial 1.0.0), so that limit also applies to the built programs.
