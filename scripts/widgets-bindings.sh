#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.7.2
bindgen=0.62.1
out="$PWD/crates/nsh-widgets-cli/src/win/bindings.rs"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://api.nuget.org/v3-flatcontainer/microsoft.windowsappsdk.widgets/$version/microsoft.windowsappsdk.widgets.$version.nupkg" -o "$tmp/widgets.nupkg"
unzip -p "$tmp/widgets.nupkg" metadata/Microsoft.Windows.Widgets.winmd > "$tmp/widgets.winmd"

mkdir -p "$tmp/gen/src"
cat > "$tmp/gen/Cargo.toml" <<TOML
[package]
name = "gen"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
windows-bindgen = "=$bindgen"

[workspace]
TOML
cat > "$tmp/gen/src/main.rs" <<'RS'
fn main() {
    let args: Vec<String> = std::env::args().collect();
    windows_bindgen::bindgen([
        "--in", "default", &args[1],
        "--out", &args[2],
        "--filter", "Microsoft.Windows.Widgets.Providers", "Microsoft.Windows.Widgets.WidgetSize",
        "--reference", "windows,skip-root,Windows",
        "--implement",
        "--flat",
    ])
    .unwrap();
}
RS
mkdir -p "$(dirname "$out")"
CARGO_TARGET_DIR="$tmp/target" cargo run -q --manifest-path "$tmp/gen/Cargo.toml" -- "$tmp/widgets.winmd" "$out"
rustfmt --edition 2024 "$out"
