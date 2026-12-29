#!/bin/sh
set -eu
install_rzsh() {
  case "${1:-default}" in
    minimal|default|full) ;;
    -h|--help) echo 'Usage: ./install.sh [minimal|default|full]'; return ;;
    *) echo 'Usage: ./install.sh [minimal|default|full]' >&2; exit 2 ;;
  esac
  [ "$#" -le 1 ] || exit 2
  [ "$(uname -s)" = Darwin ] || { echo 'This binary requires macOS' >&2; exit 1; }
  version=0.1.6
  arch=$(uname -m)
  # Rosetta reports x86_64 even on Apple Silicon.
  if [ "$arch" = x86_64 ] && [ "$(/usr/sbin/sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
    arch=arm64
  fi
  case "$arch" in
    arm64) expected=98d4b7a3084310f8edbda0d145a74a32f93cf0e93d9c960b709a70dd38c86591 ;;
    x86_64) expected=763dfaca4a041e61f6c91bf728151c3ee3a8178d4b63a77db1f0ad2a52608a25 ;;
    *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
  esac
  url="https://github.com/FeliksLv01/rzsh/releases/download/v$version/rzsh-macos-$arch"
  tmp=$(mktemp -d)
  trap 'rm -f "$tmp/rzsh"; rmdir "$tmp"' EXIT
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 "$url" -o "$tmp/rzsh"
  actual=$(shasum -a 256 < "$tmp/rzsh")
  [ "${actual%% *}" = "$expected" ] || { echo 'Checksum mismatch' >&2; exit 1; }
  chmod 700 "$tmp/rzsh"
  "$tmp/rzsh" install "$@"
}
install_rzsh "$@"
