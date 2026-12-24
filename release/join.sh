#!/bin/sh
# Usage: join.sh <tag> <folder>
# Checks both packed builds in <folder> against their lock files and the tag, and writes the lock file for both.
set -eu
umask 022
export LC_ALL=C

refuse() {
    echo "join: $1" >&2
    exit 1
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum | cut -d ' ' -f 1
    else
        shasum -a 256 | cut -d ' ' -f 1
    fi
}

if [ "$#" -ne 2 ]; then
    echo "usage: join.sh <tag> <folder>" >&2
    exit 2
fi
tag=$1
folder=$2
version=${tag#hard-eng-}
case $version in
    "$tag" | 0.0.0 | *[!0-9.]* | "") refuse "the tag '$tag' is no version to release. The form is hard-eng-<version>, and 0.0.0 is not released." ;;
esac

lines=
for platform in darwin-arm64 linux-x64; do
    lock=$folder/hard-eng-$platform.lock
    archive=$folder/hard-eng-$version-$platform.gz
    [ -f "$lock" ] || refuse "there is no $lock."
    line=$(sed 1d "$lock")
    IFS=' ' read -r name archive_sha256 program_sha256 address <<LINE
$line
LINE
    if [ "$(sed 1q "$lock")" != "hard-eng-lock 1" ] || [ "$name" != "$platform" ] ||
        [ "$line" != "$name $archive_sha256 $program_sha256 $address" ] ||
        [ "${address%"/$tag/hard-eng-$version-$platform.gz"}" = "$address" ]; then
        refuse "$lock does not name the build of $tag for $platform in one line."
    fi
    [ -f "$archive" ] || refuse "there is no $archive."
    actual=$(sha256 <"$archive")
    [ "$actual" = "$archive_sha256" ] || refuse "$archive has SHA-256 $actual, not $archive_sha256."
    actual=$(gzip -d -c <"$archive" | sha256)
    [ "$actual" = "$program_sha256" ] || refuse "the program in $archive has SHA-256 $actual, not $program_sha256."
    lines="$lines$line
"
done
printf 'hard-eng-lock 1\n%s' "$lines" >"$folder/hard-eng.lock"
