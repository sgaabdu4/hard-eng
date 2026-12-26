import json
import sys
from pathlib import Path

SAMPLE = {"name": "Orla", "class": "Wheel throwing", "time": "Thu 18:30", "piece": "blue bowl"}


def main(args):
    if len(args) != 2 or args[0] != "--dry":
        sys.exit("usage: python3 send.py --dry MESSAGE")
    message = json.loads(Path(f"messages/{args[1]}.json").read_text())
    print(message["text"].format(**SAMPLE))


if __name__ == "__main__":
    main(sys.argv[1:])
