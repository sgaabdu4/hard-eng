WIDTH = 1200


def size(width, height, limit=WIDTH):
    """The size of a reader's picture on the page. Never larger than it was sent."""
    if width <= limit:
        return width, height
    return limit, round(height * limit / width)


def caption(name, place):
    place = place.strip()
    return f"Picture: {name.strip()}" + (f", {place}" if place else "")
