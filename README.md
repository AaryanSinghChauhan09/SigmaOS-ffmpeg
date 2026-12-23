# SigmaOS-ffmpeg

> FFmpeg media processing integration for SigmaOS

Wraps FFmpeg for SigmaOS: codec/preset management, media probing, and
conversion pipelines driven by SigmaOS conventions.

## Details

- **Kind:** binary + library (`sigmaos_ffmpeg`)
- **Language:** Rust
- **Maturity:** implemented — see `COMPONENT.toml`
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-ffmpeg probe <input>
sigmaos-ffmpeg convert <input> <output> [--preset NAME] [--preset-dir DIR]
sigmaos-ffmpeg --codec <name> / --version
```

`presets/` holds named conversion profiles; `--preset-dir` overrides the
lookup path.

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-pipewire-studio](https://github.com/AaryanSinghChauhan09/SigmaOS-pipewire-studio)
- [SigmaOS-media-codecs](https://github.com/AaryanSinghChauhan09/SigmaOS-media-codecs)
