#!/usr/bin/env bash
# Baut HoKesteral für Windows (x64) unter Linux und erzeugt den Installer dist/HoKesteral-Setup-<version>.exe
# Voraussetzungen: rustup target add x86_64-pc-windows-msvc; cargo install cargo-xwin; clang/lld
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
T=x86_64-pc-windows-msvc
cargo xwin build --release -p hokesteral --target $T
EXE="$PWD/target/$T/release/hokesteral.exe"
HOKESTERAL_EXE="$EXE" cargo xwin build --release -p hokesteral-setup --target $T
VER=$(grep -m1 '^version' crates/hokesteral-setup/Cargo.toml | cut -d'"' -f2)
mkdir -p dist
cp "target/$T/release/hokesteral-setup.exe" "dist/HoKesteral-Setup-$VER.exe"
cp "$EXE" "dist/HoKesteral-$VER-portable.exe"
ls -la dist
