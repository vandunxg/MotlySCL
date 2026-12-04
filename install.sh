#!/bin/sh
set -eu

if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
    printf '%s\n' 'MotlySCL requires Linux x86_64.' >&2
    exit 1
fi
for command in curl sha256sum awk mktemp install; do
    if ! command -v "$command" >/dev/null 2>&1; then
        printf 'Missing required command: %s\n' "$command" >&2
        exit 1
    fi
done

asset=motly-scl-linux-x86_64
base=https://github.com/vandunxg/MotlySCL/releases/download/v1.8.0
work=$(mktemp -d)
staged=
trap 'rm -rf "$work"; [ -z "$staged" ] || rm -f "$staged"' EXIT HUP INT TERM

curl -fL --retry 2 -o "$work/$asset" "$base/$asset"
curl -fL --retry 2 -o "$work/SHA256SUMS-linux.txt" "$base/SHA256SUMS-linux.txt"
checksum=$(awk -v asset="$asset" '
    $2 == asset && length($1) == 64 && $1 !~ /[^0-9a-fA-F]/ { hash = $1; count++ }
    END { if (count == 1) print hash; else exit 1 }
' "$work/SHA256SUMS-linux.txt") || {
    printf '%s\n' 'Invalid or missing release checksum.' >&2
    exit 1
}
(cd "$work" && printf '%s  %s\n' "$checksum" "$asset" | sha256sum -c -)

install_dir="${HOME:?HOME is required}/.local/bin"
mkdir -p "$install_dir"
staged=$(mktemp "$install_dir/.motly-scl.XXXXXX")
install -m 755 "$work/$asset" "$staged"
mv -f "$staged" "$install_dir/motly-scl"
staged=
printf 'Installed to %s/motly-scl\n' "$install_dir"
printf '%s\n' 'Run ~/.local/bin/motly-scl (or add ~/.local/bin to PATH).'
