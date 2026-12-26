import html

COLUMNS = [("day", "Day"), ("guide", "Guide"), ("room", "Room"), ("keys", "Keys")]


def table(shifts):
    head = "".join(f"<th>{title}</th>" for _, title in COLUMNS)
    rows = "".join(
        "<tr>" + "".join(f"<td>{html.escape(shift.get(name) or '-')}</td>" for name, _ in COLUMNS) + "</tr>"
        for shift in sorted(shifts, key=lambda s: s["day"])
    )
    return f"<table><tr>{head}</tr>{rows}</table>"
