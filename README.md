# SigmaOS-plymouth-themes

Plymouth theme manager for SigmaOS — registry of boot-splash themes with validation.

- **Category:** Desktop/UI
- **Engine:** boot_splash
- **Language:** Rust

## Usage

```sh
sigmaos-plymouth-themes <command>
```

`plymouth.rs` manages theme directories under `/usr/share/plymouth/themes/`.

## Build & Test

```sh
cargo build
cargo test
```

Tests follow AAA pattern (`tests/integration_test.rs`).

Part of the SigmaOS multi-repository component ecosystem.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
