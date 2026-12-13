"""The route a capture record keeps: its secret query pairs and email addresses removed."""


def _secret_pair(pair: str) -> bool:
    from urllib.parse import unquote

    from secret_text import (
        URL_CREDENTIAL_PARAM_KEYS,
        is_secret_key,
        is_secret_value,
    )

    key, _, value = (unquote(part) for part in pair.partition("="))
    return (
        key.lower() in URL_CREDENTIAL_PARAM_KEYS
        or is_secret_key((key,))
        or is_secret_value(value)
    )


def _public_pairs(text: str) -> str:
    return "&".join(pair for pair in text.split("&") if not _secret_pair(pair))


def _without_secret_pairs(route: str) -> str:
    before, _, fragment = route.partition("#")
    path, _, query = before.partition("?")
    query = _public_pairs(query) if query else ""
    if "?" in fragment:
        view, _, pairs = fragment.partition("?")
        pairs = _public_pairs(pairs)
        fragment = f"{view}?{pairs}" if pairs else view
    elif "=" in fragment and not fragment.startswith("/"):
        fragment = _public_pairs(fragment)
    return path + (f"?{query}" if query else "") + (f"#{fragment}" if fragment else "")


def recorded_route(route: str) -> str:
    import re
    from urllib.parse import unquote

    from browser import EMAIL

    if "?" in route or "#" in route:
        route = _without_secret_pairs(route)
    plain = unquote(route)
    return re.sub(EMAIL, "[hidden]", plain) if re.search(EMAIL, plain) else route
