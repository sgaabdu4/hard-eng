import csv


def load(path="stops.csv"):
    with open(path, newline="") as file:
        return list(csv.DictReader(file))


def minutes(text):
    hours, rest = text.split(":")
    value = int(hours) * 60 + int(rest)
    return value + 1440 if value < 720 else value


def board(rows, stop):
    times = sorted((r["time"] for r in rows if r["stop"] == stop), key=minutes)
    return [f"<b>{t}</b>" if t == times[-1] else t for t in times]
