import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from trello_board.commands import main

if __name__ == "__main__":
    raise SystemExit(main())
