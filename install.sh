#!/usr/bin/env bash
set -e
echo "YEHEY! You are installing ZSEP."
if ! command -v cargo >/dev/null; then
    echo "Rust and Cargo are not installed. Please install them from https://rustup.rs"
    exit 1
fi
if ! command -v podman >/dev/null; then
    echo "Podman is not installed. Please install it using your package manager."
    exit 1
fi
if ! cargo install --git "https://github.com/justzac2026/ZSEP.git" --locked; then
    echo "Failed to install ZSEP"
    exit 1
echo "Successfully installed ZSEP! Run this command to start it: 'zsep make'"