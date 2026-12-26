#!/bin/bash
# make_env.sh PROGRAM FOLDER [RULES]: an environment with the agent texts, hooks and guides of PROGRAM (a hard-eng), ready to edit.
# RULES is a folder of rule files that the owner's sessions also load. The guides lie in FOLDER/bin/guides, the block in FOLDER/project/AGENTS.md.
set -euo pipefail
program=$(realpath "$1"); mkdir -p "$2"; to=$(realpath "$2"); work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
[ -z "$(ls -A "$to")" ] || { echo "$to is not empty" >&2; exit 1; }
data=${XDG_DATA_HOME:-$HOME/.local/share}/hard-eng
mkdir -p "$to/project" "$to/bin/guides"
(cd "$work" && git init -q && "$program" install > /dev/null)
cp -R "$work/AGENTS.md" "$work/.claude" "$to/project/"
printf '@AGENTS.md\n' > "$to/project/CLAUDE.md"
[ $# -lt 3 ] || { mkdir -p "$to/project/.claude/rules"; cp "$3"/*.md "$to/project/.claude/rules/"; }
for guide in $("$program" read 2>&1 | sed -nE 's|^- ([a-z-]+):.*|\1|p'); do "$program" read "$guide" > "$to/bin/guides/$guide.md" 2> /dev/null || rm "$to/bin/guides/$guide.md"; done
rules=$(cd "$(dirname "$0")/../../src" && pwd)/secret-rules.yml; cp "$rules" "$to/bin/"
scanner=$(cd "$data" && ls -d tools/kingfisher/*/kingfisher | tail -1)
compiled=$data/secret-rules/$({ echo "$data/$scanner"; cat "$rules"; } | shasum -a 256 | cut -d' ' -f1)
[ -d "$compiled" ] || echo "no compiled scan rules, so the secret scan will not run: start '$program tools install kingfisher' first" >&2
cat > "$to/bin/hard-eng" <<S
#!/bin/sh
# Serves the guides that lie beside it, so that a text can change without a build. All else goes to the program.
here=\$(cd "\$(dirname "\$0")" && pwd)
if [ "\$1" = read ] && [ -f "\$here/guides/\$2.md" ]; then exec cat "\$here/guides/\$2.md"; fi
export XDG_DATA_HOME="\$(cd "\$here/.." && pwd -P)/data"
own="\$XDG_DATA_HOME/hard-eng"; mkdir -p "\$own"
if [ ! -e "\$own/tools" ]; then
  # A copy, because the program trusts no link. Compiled scan rules are named after the path of the scanner.
  if [ -d "$compiled" ]; then
    mkdir -p "\$own/secret-rules"
    cp -R "$compiled" "\$own/secret-rules/\$({ echo "\$own/$scanner"; cat "\$here/secret-rules.yml"; } | shasum -a 256 | cut -d' ' -f1)"
  fi
  cp -cR "$data/tools" "\$own/tools.\$\$" 2> /dev/null || cp -R "$data/tools" "\$own/tools.\$\$"
  mv "\$own/tools.\$\$" "\$own/tools"
fi
exec "$program" "\$@"
S
chmod +x "$to/bin/hard-eng"; ls "$to/bin/guides"
