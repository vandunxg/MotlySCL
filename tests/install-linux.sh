#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
mkdir -p "$tmp/bin" "$tmp/home" "$tmp/assets"
printf '#!/bin/sh\nprintf "fixture\\n"\n' > "$tmp/assets/motly-scl-linux-x86_64"
(cd "$tmp/assets" && sha256sum motly-scl-linux-x86_64 > SHA256SUMS-linux.txt)

cat > "$tmp/bin/curl" <<'EOF'
#!/bin/sh
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o|--output) out=$2; shift 2 ;;
        http*) url=$1; shift ;;
        *) shift ;;
    esac
done
cp "$FIXTURES/${url##*/}" "$out"
EOF
cat > "$tmp/bin/uname" <<'EOF'
#!/bin/sh
case "$1" in -s) printf 'Linux\n' ;; -m) printf '%s\n' "${MOCK_ARCH:-x86_64}" ;; esac
EOF
chmod +x "$tmp/bin/curl" "$tmp/bin/uname"
export FIXTURES="$tmp/assets" HOME="$tmp/home" PATH="$tmp/bin:$PATH"

sh "$root/install.sh"
test -x "$HOME/.local/bin/motly-scl"
test "$("$HOME/.local/bin/motly-scl")" = fixture

printf 'changed\n' > "$tmp/assets/motly-scl-linux-x86_64"
if sh "$root/install.sh"; then
    printf 'installer accepted a bad checksum\n' >&2
    exit 1
fi
test "$("$HOME/.local/bin/motly-scl")" = fixture

if MOCK_ARCH=aarch64 sh "$root/install.sh"; then
    printf 'installer accepted unsupported architecture\n' >&2
    exit 1
fi
