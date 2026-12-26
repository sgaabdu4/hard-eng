import json
import sys


def total(order, prices):
    return round(sum(prices[item] * kilos for item, kilos in order.items()), 2)


if __name__ == "__main__":
    data = json.load(open("orders.json"))
    for tank, order in data["orders"].items():
        print(f"{tank:12} {total(order, data['prices']):8.2f}")
    sys.exit(0)
