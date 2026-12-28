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
  url=https://github.com/FeliksLv01/rzsh/releases/download/v0.1.4/rzsh-macos-universal
  expected=18a0d48869a5bda72b92095655d4a0154db6614ab944cf3f8a72ed11d3a44d09
  tmp=$(mktemp -d)
  trap 'rm -f "$tmp/rzsh"; rmdir "$tmp"' EXIT
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 "$url" -o "$tmp/rzsh"
  actual=$(shasum -a 256 < "$tmp/rzsh")
  [ "${actual%% *}" = "$expected" ] || { echo 'Checksum mismatch' >&2; exit 1; }
  chmod 700 "$tmp/rzsh"
  "$tmp/rzsh" install "$@"
}
install_rzsh "$@"
