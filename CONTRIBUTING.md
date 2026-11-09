# Contributing

filefinder is a personal project, but issues and pull requests are welcome.

- `cargo check --workspace --all-targets` must pass with no warnings.
- `cargo build --profile fast --workspace` gives a quick optimised build in `target/fast/`;
  run it with `./target/fast/filefinder --gui`.
- Keybindings live in `keys.toml`. After editing it, regenerate the Rust table:
  `./tools/filefinder-keymap-gen <scratch>.js --rust src/keys_generated.rs --catalog i18n/en/filefinder.json`.
- New interface strings go in `i18n/en/filefinder.json`, which is compiled in.
- Keep commits focused, and say why a change is needed in the message.
