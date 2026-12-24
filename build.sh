#!/bin/bash
# Builds build/Dockt.exe. Needs Rust with the target x86_64-pc-windows-gnu, and g++-mingw-w64-x86-64-posix.
set -e
cd "$(dirname "$0")"
T=x86_64-pc-windows-gnu
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
export RUSTFLAGS="-C target-feature=+crt-static"
mkdir -p build
cargo build --release --target $T --bin Dockt
cp target/$T/release/Dockt.exe build/
ls -la build/*.exe
