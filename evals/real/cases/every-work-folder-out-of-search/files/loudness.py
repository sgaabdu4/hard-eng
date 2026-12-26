import json


def gain(measured, target):
    """How much to turn a mix up or down, in dB. Never more than 6 up."""
    return min(round(target - measured, 1), 6.0)


if __name__ == "__main__":
    for name, target in json.load(open("targets.json")).items():
        print(f"{name:10} {target} LUFS")
