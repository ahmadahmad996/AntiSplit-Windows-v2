#!/usr/bin/env bash
# Cross-compile AntiSplit.exe from Linux (uses rustup toolchain in /dev-server/.tools + nix mingw).
set -e
cd "$(dirname "$0")"
export RUSTUP_HOME=/dev-server/.tools/rustup CARGO_HOME=/dev-server/.tools/cargo
T=$RUSTUP_HOME/toolchains/stable-x86_64-unknown-linux-gnu/bin
MG=/nix/store/ij1g08h3hlx8y3h3mwsi2hgmylp2yfmc-x86_64-w64-mingw32-gcc-wrapper-15.3.0/bin
export PATH=$T:$MG:$PATH
export RUSTFLAGS="-L /nix/store/j4gz7xycvp9qpam7l9fp18m1w1cf2s08-mingw_w64-pthreads-x86_64-w64-mingw32-13.0.0/lib"
cargo build --release --target x86_64-pc-windows-gnu "$@"
