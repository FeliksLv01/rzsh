#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src/rzsh"
for arch in aarch64 x86_64; do
  cargo build --release --locked --target "$arch-apple-darwin"
done
mkdir -p target/dist
out=target/dist/rzsh-macos-universal
lipo -create target/aarch64-apple-darwin/release/rzsh target/x86_64-apple-darwin/release/rzsh -output "$out"
codesign --force --sign - --timestamp=none "$out"
codesign --verify --strict --all-architectures "$out"
lipo -archs "$out"
cd target/dist
shasum -a 256 rzsh-macos-universal > rzsh-macos-universal.sha256
cat rzsh-macos-universal.sha256
version=$(./rzsh-macos-universal --version | cut -d' ' -f2)
hash=$(cut -d' ' -f1 rzsh-macos-universal.sha256)
cat >rzsh.json <<JSON
{
  "schema": 1,
  "releases": [{
    "version": "$version",
    "assets": [{
      "name": "rzsh-macos-universal",
      "url": "https://github.com/FeliksLv01/rzsh/releases/download/v$version/rzsh-macos-universal",
      "digest": "sha256:$hash"
    }]
  }]
}
JSON
