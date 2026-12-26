import json
import sys
from pathlib import Path

from payouts.fees import site_fee

DATA = Path(__file__).parent.parent / "data"
PRICE_PER_KG = 7.50


def payouts(month):
    keepers = json.loads((DATA / "keepers.json").read_text())
    year, number = map(int, month.split("-"))
    for keeper in keepers:
        kilos = keeper["honey_kg"].get(month)
        if kilos is None:
            continue
        fee = site_fee(keeper, year, number)
        yield keeper["name"], kilos, fee, round(kilos * PRICE_PER_KG - fee, 2)


if __name__ == "__main__":
    for name, kilos, fee, amount in payouts(sys.argv[1]):
        print(f"{name:16} {kilos:6.1f} kg   fee {fee:6.2f}   pays out {amount:8.2f}")
