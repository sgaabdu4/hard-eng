import csv
import sys
from collections import Counter


def main(path):
    with open(path, encoding="utf-8") as file:
        rows = list(csv.DictReader(file))
    routes = Counter(row["route"] for row in rows)
    print(f"{len(rows)} sailings on {len(routes)} routes")
    for route, count in sorted(routes.items()):
        print(f"  {route}: {count}")
    for row in rows:
        if not row["arrives"]:
            print(f"no arrival time: {row['route']} {row['leaves']}")


if __name__ == "__main__":
    main(sys.argv[1])
