from calendar import monthrange
from datetime import date

SITE_FEE = 45.00


def site_fee(keeper, year, month):
    days = monthrange(year, month)[1]
    left = keeper.get("left")
    if left:
        last = date.fromisoformat(left)
        if (last.year, last.month) == (year, month):
            return round(SITE_FEE * last.day / days, 2)
    return SITE_FEE
