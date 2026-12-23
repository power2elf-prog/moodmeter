#!/usr/bin/env sh
# Все локальные проверки перед push. Нужен Rust >= 1.95.
set -eu
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
if rustup target list --installed 2>/dev/null | grep -q '^x86_64-pc-windows-gnu$'; then
    cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
else
    echo "windows-таргета нет: Windows-сборку проверит только CI"
fi
