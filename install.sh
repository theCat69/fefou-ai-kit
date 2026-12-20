#!/bin/sh
# Installs the latest fak release (Linux and macOS).
#
#   curl -fsSL https://raw.githubusercontent.com/theCat69/fefou-ai-kit/main/install.sh | sh
#
# Installs to ~/.local/bin, or to $FAK_INSTALL_DIR if set. Afterwards, `fak self-update`
# keeps it up to date.
set -eu

repo="theCat69/fefou-ai-kit"
install_dir="${FAK_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
  Linux) os="unknown-linux-musl" ;;
  Darwin) os="apple-darwin" ;;
  *)
    echo "fak: unsupported system $(uname -s); download a binary from https://github.com/$repo/releases" >&2
    exit 1
    ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch="x86_64" ;;
  arm64 | aarch64) arch="aarch64" ;;
  *)
    echo "fak: unsupported CPU $(uname -m)" >&2
    exit 1
    ;;
esac

asset="fak-$arch-$os"
url="https://github.com/$repo/releases/latest/download/$asset"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading $url"
curl -fsSL "$url" -o "$tmp/fak"
curl -fsSL "$url.sha256" -o "$tmp/fak.sha256"

expected="$(cut -d ' ' -f 1 < "$tmp/fak.sha256")"
if command -v sha256sum > /dev/null 2>&1; then
  actual="$(sha256sum "$tmp/fak" | cut -d ' ' -f 1)"
else
  actual="$(shasum -a 256 "$tmp/fak" | cut -d ' ' -f 1)"
fi
if [ "$expected" != "$actual" ]; then
  echo "fak: checksum mismatch (expected $expected, got $actual); nothing installed" >&2
  exit 1
fi

mkdir -p "$install_dir"
chmod +x "$tmp/fak"
mv "$tmp/fak" "$install_dir/fak"
echo "Installed fak to $install_dir/fak"

case ":$PATH:" in
  *":$install_dir:"*) ;;
  *) echo "Note: $install_dir is not in your PATH; add it to use \`fak\` directly." ;;
esac
