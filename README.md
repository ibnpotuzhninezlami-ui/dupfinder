# dupfinder

Blazingly fast duplicate file finder written in Rust.

Uses **file size pre-filtering** + **BLAKE3** hashing → extremely fast and 100% accurate.

## Features

- Recursive scan (all subdirectories)
- Zero false positives (cryptographic hash)
- Very fast (streams files, groups by size first)
- Cross-platform (Linux, macOS, Windows)

## Installation

```bash
# From GitHub
cargo install --git https://github.com/ibnpotuzhninezlami-ui/dupfinder.git

# Or clone and build
git clone https://github.com/ibnpotuzhninezlami-ui/dupfinder.git
cd dupfinder
cargo build --release
sudo cp target/release/dupfinder /usr/local/bin/   # Linux/macOS# dupfinder
