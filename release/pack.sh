#!/bin/sh
# Usage: pack.sh <program> <platform> <address of the folder that will hold the archive> <folder>
# Writes the archive and the lock file with its one line. The same program gives the same bytes.
set -eu
umask 022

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

said=$("$program" --version)
version=${said#hard-eng }
case $version in
    "$said" | *[!0-9.]* | "")
        echo "pack: '$program --version' said '$said', not 'hard-eng <version>'." >&2
        exit 1
        ;;
esac

mkdir -p -- "$folder"
archive=hard-eng-$version-$platform.gz
gzip -n -9 -c <"$program" >"$folder/$archive"
printf 'hard-eng-lock 1\n%s %s %s %s\n' "$platform" "$(sha256 "$folder/$archive")" "$(sha256 "$program")" \
    "$address/$archive" >"$folder/hard-eng-$platform.lock"
