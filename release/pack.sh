#!/bin/sh
# Usage: pack.sh <program> <platform> <address of the folder that will hold the archive> <folder>
# Writes the archive and the lock file with its one line. The same program gives the same bytes.
set -eu
umask 022
export LC_ALL=C

refuse() {
    echo "pack: $1" >&2
    exit 1
}

if [ "$#" -ne 4 ]; then
    echo "usage: pack.sh <program> <platform> <address> <folder>" >&2
    exit 2
fi
case $1 in */*) program=$1 ;; *) program=./$1 ;; esac
platform=$2
address=${3%/}
folder=$4

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum <"$1" | cut -d ' ' -f 1
    else
        shasum -a 256 <"$1" | cut -d ' ' -f 1
    fi
}

case $platform in
    linux-x64 | darwin-arm64) ;;
    *) refuse "there is no platform '$platform'. The platforms are linux-x64 and darwin-arm64." ;;
esac
case $address in
    *[!0-9A-Za-z./:_-]*) refuse "the address '$address' holds a character that a lock file may not hold." ;;
    https://?*) ;;
    *) refuse "the address '$address' is not https." ;;
esac
said=$("$program" --version)
version=${said#hard-eng }
case $version in
    "$said" | *[!0-9.]* | "")
        refuse "'$program --version' said '$said', not 'hard-eng <version>'."
        ;;
esac

mkdir -p -- "$folder"
archive=hard-eng-$version-$platform.gz
gzip -n -9 -c <"$program" >"$folder/$archive"
gzip -d -c <"$folder/$archive" | cmp -s - "$program" || refuse "the archive does not hold the program."
archive_sha256=$(sha256 "$folder/$archive")
program_sha256=$(sha256 "$program")
[ "${#archive_sha256}${#program_sha256}" = 6464 ] || refuse "the SHA-256 cannot be made."
printf 'hard-eng-lock 1\n%s %s %s %s\n' "$platform" "$archive_sha256" "$program_sha256" "$address/$archive" \
    >"$folder/hard-eng-$platform.lock"
