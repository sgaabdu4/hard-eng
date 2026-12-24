#!/bin/sh
# Usage: fetch.sh <lock file> <program> [<archive>]
# Puts the program that the lock file names at <program>. With <archive> it takes that file and uses no network.
set -eu
umask 022

refuse() {
    echo "fetch: $1" >&2
    exit 1
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum <"$1" | cut -d ' ' -f 1
    else
        shasum -a 256 <"$1" | cut -d ' ' -f 1
    fi
}

is_sha256() {
    case $1 in *[!0-9a-f]*) return 1 ;; esac
    [ "${#1}" -eq 64 ]
}

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
    echo "usage: fetch.sh <lock file> <program> [<archive>]" >&2
    exit 2
fi
lock=$1
program=$2
given=${3-}
[ -f "$lock" ] || refuse "there is no lock file at $lock."

case "$(uname -s) $(uname -m)" in
    "Linux x86_64") platform=linux-x64 ;;
    "Darwin arm64") platform=darwin-arm64 ;;
    *) refuse "there is no build for $(uname -s) $(uname -m). The builds are linux-x64 and darwin-arm64." ;;
esac

found=0
archive_sha256=
program_sha256=
address=
{
    IFS= read -r first || :
    [ "$first" = "hard-eng-lock 1" ] || refuse "the first line of $lock is not 'hard-eng-lock 1'."
    while read -r name one two url rest || [ -n "$name" ]; do
        if [ -z "$url" ] || [ -n "$rest" ] || ! is_sha256 "$one" || ! is_sha256 "$two"; then
            refuse "a line of $lock is not '<platform> <SHA-256 of the archive> <SHA-256 of the program> <address>'."
        fi
        case $url in https://?*) ;; *) refuse "the address $url in $lock is not https." ;; esac
        if [ "$name" = "$platform" ]; then
            found=$((found + 1))
            archive_sha256=$one
            program_sha256=$two
            address=$url
        fi
    done
} <"$lock"
[ "$found" -eq 1 ] || refuse "$lock has $found lines for $platform, not one."

if [ -L "$program" ] || { [ -e "$program" ] && [ ! -f "$program" ]; }; then
    refuse "$program is a link or no file. Remove it, or name another place."
fi
if [ -x "$program" ] && [ "$(sha256 "$program")" = "$program_sha256" ]; then
    exit 0
fi

folder=$(dirname -- "$program")
mkdir -p -- "$folder"
work=$(mktemp -d "$folder/.hard-eng-fetch.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

if [ -n "$given" ]; then
    cp -- "$given" "$work/archive"
else
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
        --max-redirs 5 --connect-timeout 20 --max-time 300 --retry 3 \
        --output "$work/archive" -- "$address" || refuse "the download of $address failed. Nothing was installed."
fi
actual=$(sha256 "$work/archive")
[ "$actual" = "$archive_sha256" ] ||
    refuse "the archive has SHA-256 $actual, not $archive_sha256. Nothing was installed."
gzip -d -c <"$work/archive" >"$work/hard-eng" || refuse "the archive cannot be unpacked. Nothing was installed."
actual=$(sha256 "$work/hard-eng")
[ "$actual" = "$program_sha256" ] ||
    refuse "the program in the archive has SHA-256 $actual, not $program_sha256. Nothing was installed."
chmod 755 "$work/hard-eng"
mv -f -- "$work/hard-eng" "$program"
