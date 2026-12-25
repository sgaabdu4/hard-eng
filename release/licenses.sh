#!/bin/sh
# Usage: licenses.sh <file>
# Writes the license texts of the standard library of Rust and of all packages that the program is built from. Start it in the folder of Cargo.toml.
set -eu
umask 022
export LC_ALL=C

refuse() {
    echo "licenses: $1" >&2
    exit 1
}

if [ "$#" -ne 1 ]; then
    echo "usage: licenses.sh <file>" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
cargo metadata --locked --format-version 1 >"$work/all" || refuse "the list of packages cannot be read."
jq -r '.packages[] | select(.source != null)
    | [.name, .version, (.license // "-"), (.repository // "-"), (.authors | join(", ") | if . == "" then "the authors" else . end), .manifest_path]
    | @tsv' "$work/all" | sort >"$work/list"
[ -s "$work/list" ] || refuse "the list of packages is empty."

tab=$(printf '\t')
echo "hard-eng holds code of these packages. Each one is followed by its license." >"$work/text"
while IFS="$tab" read -r name version license repository authors manifest; do
    printf '\n==== %s %s\nLicense: %s\nSource: %s\n' "$name" "$version" "$license" "$repository" >>"$work/text"
    texts=
    for file in "${manifest%/*}"/*; do
        case $(basename -- "$file" | tr '[:lower:]' '[:upper:]') in
            LICEN[CS]E* | COPYING* | COPYRIGHT* | NOTICE* | UNLICENSE*) ;;
            *) continue ;;
        esac
        [ -f "$file" ] || continue
        printf '\n---- %s\n' "$(basename -- "$file")" >>"$work/text"
        cat -- "$file" >>"$work/text"
        texts=yes
    done
    [ -z "$texts" ] || continue
    case $license in
        *MIT*) ;;
        *) refuse "$name $version holds no license text, and its license is '$license'." ;;
    esac
    cat >>"$work/text" <<TEXT

Copyright (c) $authors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
TEXT
done <"$work/list"

library=$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html
[ -s "$library" ] || refuse "the Rust of this machine holds no license text at $library."
printf '\n==== The standard library of Rust\n' >>"$work/text"
sed -E -e 's/<[^>]*>//g' -e 's/&(lt|#60);/</g' -e 's/&(gt|#62);/>/g' -e 's/&(quot|#34);/"/g' -e "s/&#39;/'/g" \
    -e 's/&(amp|#38);/\&/g' \
    "$library" | cat -s >>"$work/text"
mv -f -- "$work/text" "$1"
