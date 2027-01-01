import http.client
import json
import re
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import IO, NamedTuple, override

from .shapes import Json, Obj, obj, parse_time, text

BASE = "https://api.trello.com/1"
RETRIES = 5
RATE_HEADERS = (("retry-after", 1.0), ("x-rate-limit-api-token-interval-ms", 0.001))
DEFAULT_WAIT = 10.0
WAIT_LIMIT = 60.0
TRELLO_HOST = "api.trello.com"


class TrelloError(Exception):
    pass


class Refused(TrelloError):
    """Trello turned the request down, so nothing was done."""


class TokenRefused(Refused):
    pass


@dataclass(frozen=True)
class Secrets:
    key: str
    token: str


class Reply(NamedTuple):
    status: int
    headers: dict[str, str]
    body: bytes


# Words that are a key or a token by their form, whoever's they are.
SECRET_WORD = re.compile(
    r"(?<![A-Za-z0-9])(?:sk|rk)_(?:live|test)_\w+"
    # A key glued to a word has digits or a long form, which a name such as task_test_plan has not.
    r"|(?:sk|rk)_(?:live|test)_(?:(?=[A-Za-z]*\d)[A-Za-z0-9]{6,}|[A-Za-z0-9]{16,})"
    r"|gh[pousr]_\w{10,}|github_pat_\w+|xox[abprs]-[\w-]{10,}"
    r"|AKIA[0-9A-Z]{16}|ATTA[0-9A-Za-z]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY"
)


def holds_secret(value: str, known: list[str]) -> bool:
    return SECRET_WORD.search(value) is not None or any(word in value for word in known if word)


def redact(value: str, secrets: Secrets) -> str:
    for secret in (secrets.key, secrets.token):
        if secret:
            value = value.replace(secret, "***")
    return value


def refusal(body: bytes) -> TokenRefused:
    """What a 401 turned down, told to the person once. The body can hold the key, so none of it is repeated."""
    said = body.lower()
    if b"invalid token" in said or b"expired token" in said:
        return TokenRefused("Trello refused the token: it is revoked or expired; make a new one")
    if b"invalid key" in said:
        return TokenRefused("Trello refused the API key; check the key in the secrets")
    return TokenRefused(
        "Trello refused this request (401): the account may have no right to this board, "
        "or the token lacks a scope"
    )


class StripAuthRedirects(urllib.request.HTTPRedirectHandler):
    @override
    def redirect_request(
        self,
        req: urllib.request.Request,
        fp: IO[bytes],
        code: int,
        msg: str,
        headers: http.client.HTTPMessage,
        newurl: str,
    ) -> urllib.request.Request | None:
        if req.get_method() not in ("GET", "HEAD"):
            return None
        moved = super().redirect_request(req, fp, code, msg, headers, newurl)
        target = urllib.parse.urlsplit(newurl)
        if moved is None or (target.scheme, target.hostname) == ("https", TRELLO_HOST):
            return moved
        moved.remove_header("Authorization")
        parts = urllib.parse.urlsplit(moved.full_url)
        kept = [
            pair
            for pair in urllib.parse.parse_qsl(parts.query)
            if pair[0] not in ("key", "token")
        ]
        query = urllib.parse.urlencode(kept)
        moved.full_url = urllib.parse.urlunsplit(parts._replace(query=query))
        return moved


OPENER = urllib.request.build_opener(StripAuthRedirects())


def read_body(error: urllib.error.HTTPError) -> bytes:
    try:
        return error.read()
    except (OSError, http.client.HTTPException):
        return b""


def transport(request: urllib.request.Request) -> Reply:
    try:
        with OPENER.open(request, timeout=30) as response:
            return Reply(response.status, lowered(response.headers), response.read())
    except urllib.error.HTTPError as error:
        return Reply(error.code, lowered(error.headers), read_body(error))
    except (OSError, http.client.HTTPException) as error:
        raise TrelloError(f"Trello could not be reached: {error}") from error


def lowered(headers: object) -> dict[str, str]:
    items = getattr(headers, "items", None)
    return {str(k).lower(): str(v) for k, v in items()} if callable(items) else {}


def pause(seconds: float) -> None:
    time.sleep(seconds)


def wait_seconds(headers: dict[str, str]) -> float:
    for name, scale in RATE_HEADERS:
        try:
            seconds = float(headers[name]) * scale
        except (KeyError, ValueError):
            continue
        if not 0 <= seconds <= WAIT_LIMIT:
            raise Refused(
                f"Trello asks to wait {headers[name]} ({name}), outside 0 to "
                f"{WAIT_LIMIT:.0f} seconds; stop and run later"
            )
        return seconds
    return DEFAULT_WAIT


ROWS = re.compile(r"/(actions|cards/open|cards/all|lists|labels|members|checklists|attachments)$")
ROW_TEXTS = {"actions": ("id", "type", "date"), "cards/open": ("id", "idList")}
ADDED_IDS = ("/idMembers", "/idLabels")


def is_row(row: Json, needed: tuple[str, ...]) -> bool:
    if not all(text(obj(row).get(name)) for name in needed):
        return False
    if "date" not in needed:
        return True
    try:
        parse_time(text(obj(row).get("date")))
    except ValueError:
        return False
    return True


def read_whole(path: str, answer: Json) -> bool:
    """A list of rows with their ids, or the one object that the path names."""
    if found := ROWS.search(path):
        needed = ROW_TEXTS.get(found.group(1), ("id",))
        return isinstance(answer, list) and all(is_row(row, needed) for row in answer)
    return bool(text(obj(answer).get("username" if path == "/members/me" else "name")))


def one_row(answer: Json) -> Obj:
    """The row of an upload, which Trello may also send as a list of that one row."""
    return obj(answer[0] if isinstance(answer, list) and len(answer) == 1 else answer)


def write_confirmed(method: str, path: str, answer: Json) -> bool:
    """Trello answers a write with what it wrote; a delete names nothing."""
    if method == "DELETE":
        return True
    if path.endswith(ADDED_IDS):
        return isinstance(answer, list) and bool(answer)
    if path.endswith("/attachments"):
        return bool(text(one_row(answer).get("id")))
    return bool(text(obj(answer).get("id")))


def multipart(
    params: dict[str, str], files: list[tuple[str, Path]]
) -> tuple[bytes, str]:
    boundary = uuid.uuid4().hex
    parts: list[bytes] = []
    for name, value in params.items():
        head = f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n'
        parts.append(head.encode() + value.encode() + b"\r\n")
    for name, path in files:
        head = (
            f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"; '
            f'filename="{path.name}"\r\nContent-Type: application/octet-stream\r\n\r\n'
        )
        parts.append(head.encode() + path.read_bytes() + b"\r\n")
    parts.append(f"--{boundary}--\r\n".encode())
    return b"".join(parts), f"multipart/form-data; boundary={boundary}"


@dataclass
class Client:
    secrets: Secrets
    dry_run: bool = False
    planned: list[Json] = field(default_factory=list)
    answered: str = ""

    def request(
        self,
        method: str,
        path: str,
        params: dict[str, str] | None = None,
        files: list[tuple[str, Path]] | None = None,
    ) -> Json:
        if self.dry_run and method != "GET":
            names: list[Json] = [path_.name for _, path_ in files or []]
            self.planned.append(
                {
                    "method": method,
                    "path": path,
                    "params": dict(params or {}),
                    "files": names,
                }
            )
            return {}
        reply = self.send(method, path, params or {}, files or [])
        self.answered = reply.headers.get("date", "")
        try:
            answer: Json = json.loads(reply.body) if reply.body else None
        except ValueError as error:
            raise TrelloError(f"Trello sent a reply that is not JSON for {method} {path}") from error
        if method == "GET" and not read_whole(path, answer):
            raise TrelloError(f"Trello sent an answer of the wrong shape for GET {path}")
        if method != "GET" and not write_confirmed(method, path, answer):
            raise TrelloError(
                f"Trello's answer to {method} {path} does not show that it was done; "
                "read the card before you try again"
            )
        return answer

    def download(self, path: str) -> bytes:
        return self.send("GET", path, {}, []).body

    def send(
        self,
        method: str,
        path: str,
        params: dict[str, str],
        files: list[tuple[str, Path]],
    ) -> Reply:
        for _ in range(RETRIES):
            reply = transport(self.build(method, path, params, files))
            if reply.status == 429:
                pause(wait_seconds(reply.headers))
                continue
            if reply.status == 401:
                raise refusal(reply.body)
            if reply.status >= 300:
                snippet = reply.body[:100].decode(errors="replace")
                kind = Refused if 400 <= reply.status < 500 else TrelloError
                raise kind(
                    redact(
                        f"Trello answered {reply.status} for {method} {path}: {snippet}",
                        self.secrets,
                    )
                )
            return reply
        raise Refused(f"Trello kept answering 429 for {method} {path}")

    def build(
        self,
        method: str,
        path: str,
        params: dict[str, str],
        files: list[tuple[str, Path]],
    ) -> urllib.request.Request:
        auth = f'OAuth oauth_consumer_key="{self.secrets.key}", oauth_token="{self.secrets.token}"'
        headers = {"Authorization": auth, "Accept": "application/json"}
        url = BASE + path
        data: bytes | None = None
        if files:
            data, headers["Content-Type"] = multipart(params, files)
        elif method == "GET":
            url += "?" + urllib.parse.urlencode(params) if params else ""
        else:
            data = urllib.parse.urlencode(params).encode()
            headers["Content-Type"] = "application/x-www-form-urlencoded"
        return urllib.request.Request(url, data=data, headers=headers, method=method)
