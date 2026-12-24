#!/bin/bash
# Builds what is given to people: dist/segamark3native-<version>-windows-x64.zip. Run it with Git Bash.
set -e
cd "$(dirname "$0")"
name="segamark3native-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)-windows-x64"
cargo build --release
if grep -qaiE "$(id -un)|VCRUNTIME140" target/release/segamark3native.exe; then echo "ECHEC: le programme contient un nom de session ou demande une DLL"; exit 1; fi
mkdir -p "dist/$name"
cp target/release/segamark3native.exe README.md README.en.md LICENSE LICENCES.txt "dist/$name/"
(cd dist && /c/Windows/System32/tar.exe -a -cf "$name.zip" "$name" && sha256sum "$name.zip")
