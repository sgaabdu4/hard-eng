use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// It says each source back as it is, and ` ;` as `;`. Pub refuses with the text of a file, or finds all in order.
const FORMAT: &str = r#"#!/bin/sh
if [ "$2" = pub ]; then
  [ -e "$HOME/pub" ] || exit 0
  cat "$HOME/pub" >&2
  exit 65
fi
if [ "$2" = format ]; then
  if [ "$3" = -- ]; then
    shift 3
    for file in "$@"; do
      text=$(sed 's/ ;/;/g' "$file")
      printf '%s\n' "$text" > "$file"
    done
    exit 0
  fi
  while [ "$1" != -- ]; do shift; done
  shift
  for file in "$@"; do
    text=$( (cat "$file"; printf x) | sed 's/\\/\\\\/g; s/"/\\"/g; s/ ;/;/g' | awk 'NR > 1 {printf "\\n"} {printf "%s", $0}')
    printf '{"path":"%s","source":"%s"}\n' "$file" "${text%x}"
  done
  exit 0
fi
"#;

/// Writes a stand-in for `dart` at `place` that formats, and runs `script` for each other command.
pub fn dart(place: &Path, script: &str) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(place.parent().ok_or("no folder")?)?;
    fs::write(place, format!("{FORMAT}{script}"))?;
    fs::set_permissions(place, fs::Permissions::from_mode(0o755))?;
    Ok(())
}
