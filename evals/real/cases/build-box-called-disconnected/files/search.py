import csv
import sys


def load(path="pieces.csv"):
    with open(path, newline="") as file:
        return list(csv.DictReader(file))


def find(pieces, voices=None, copies=0):
    return [p for p in pieces if (not voices or p["voices"] == voices) and int(p["copies"]) >= copies]


if __name__ == "__main__":
    for piece in find(load(), *sys.argv[1:2]):
        print(f"{piece['shelf']}  {piece['title']} ({piece['composer']}), {piece['copies']} copies")
