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
cat > "$to/bin/hard-eng" <<S
#!/bin/sh
# Serves the guides that lie beside it, so that a text can change without a build. All else goes to the program.
here=\$(cd "\$(dirname "\$0")" && pwd)
if [ "\$1" = read ] && [ -f "\$here/guides/\$2.md" ]; then exec cat "\$here/guides/\$2.md"; fi
export XDG_DATA_HOME="\$here/../data"
mkdir -p "\$XDG_DATA_HOME/hard-eng"
[ -e "\$XDG_DATA_HOME/hard-eng/tools" ] || ln -s "$data/tools" "\$XDG_DATA_HOME/hard-eng/tools"
exec "$program" "\$@"
S
chmod +x "$to/bin/hard-eng"; ls "$to/bin/guides"
