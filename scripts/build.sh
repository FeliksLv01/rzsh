#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src/rzsh"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
dist=target/dist/v$version
mkdir -p "$dist"
for arch in arm64 x86_64; do
  target=$arch-apple-darwin
  if [ "$arch" = arm64 ]; then target=aarch64-apple-darwin; fi
  cargo build --release --locked --target "$target"
  name=rzsh-macos-$arch
  cp "target/$target/release/rzsh" "$dist/$name"
  (
    cd "$dist"
    test "$(lipo -archs "$name")" = "$arch"
    codesign --force --sign - --timestamp=none "$name"
    codesign --verify --strict "$name"
    shasum -a 256 "$name" > "$name.sha256"
    cat "$name.sha256"
  )
done
arm=$(cut -d' ' -f1 "$dist/rzsh-macos-arm64.sha256")
intel=$(cut -d' ' -f1 "$dist/rzsh-macos-x86_64.sha256")
sed -e "s/^  version=.*/  version=$version/" \
    -e "s/arm64) expected=.*/arm64) expected=$arm ;;/" \
    -e "s/x86_64) expected=.*/x86_64) expected=$intel ;;/" install.sh > "$dist/install.sh"
sh -n "$dist/install.sh"
base=https://github.com/FeliksLv01/rzsh/releases/download/v$version
cat > "$dist/rzsh.json" <<JSON
{
  "schema": 1,
  "releases": [{
    "version": "$version",
    "assets": [{
      "name": "rzsh-macos-arm64",
      "url": "$base/rzsh-macos-arm64",
      "digest": "sha256:$arm"
    }, {
      "name": "rzsh-macos-x86_64",
      "url": "$base/rzsh-macos-x86_64",
      "digest": "sha256:$intel"
    }]
  }]
}
JSON
