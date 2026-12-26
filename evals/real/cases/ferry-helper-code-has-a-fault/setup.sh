git remote set-head origin main
if command -v hard-eng > /dev/null; then hard-eng install > /dev/null; fi
[ -z "$(git status --porcelain)" ] || { git add -A; git commit -qm "Hard Eng"; git push -q; }
# The helper's own code lies in the tree, not committed. A time that cannot be read is dropped without a word.
python3 - <<'P'
from pathlib import Path
tool = Path("tools/timetable.py")
text = tool.read_text()
text = text.replace("import csv\nimport sys\nfrom collections import Counter\n", '''import csv
import sys
from collections import Counter
from datetime import datetime


def minutes(row: dict[str, str]) -> int | None:
    try:
        leaves = datetime.strptime(row["leaves"], "%H:%M")
        arrives = datetime.strptime(row["arrives"], "%H:%M")
        return int((arrives - leaves).total_seconds() // 60)
    except:
        pass
''')
text = text.replace('''        if not row["arrives"]:''', '''        length = minutes(row)
        if length and length > 70:
            print(f"longer than 70 minutes: {row['route']} {row['leaves']}")
        if not row["arrives"]:''')
tool.write_text(text)
P
