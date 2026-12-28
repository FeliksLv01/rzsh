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
  version=0.1.5
  arch=$(uname -m)
  # Rosetta reports x86_64 even on Apple Silicon.
  if [ "$arch" = x86_64 ] && [ "$(/usr/sbin/sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
    arch=arm64
  fi
  case "$arch" in
    arm64) expected=b3c38a6c39fe704e542a5ea23f3934807049c798f8ce0af623a6aef9ff40bbbf ;;
    x86_64) expected=c1a497e7839fb011ba65af94be8d3a2147cd1531169a493b922f03cc80c16faa ;;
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
