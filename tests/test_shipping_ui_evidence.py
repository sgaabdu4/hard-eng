"""Ship refuses UI changes without real Before and After attachments."""

from __future__ import annotations

from pathlib import Path

import pytest
import shipping
from test_shipping import (
    _DIAGRAM,
    _MIXED_UI_BODY,
    _NATIVE_VIDEO_BODY,
    _NATIVE_VIDEO_BODY_CRLF,
    _PR_URL,
    _UI_BODY,
    _UNDO,
    FakeGitHub,
    _check,
    _fixture,
    _patch_gh,
    _pull,
    _ready_outcome,
    _ui_fake,
)


def _image(_root: Path, _url: str) -> bytes:
    return b"image"


def _no_problem(*_arguments: object) -> None:
    return None


def isolate_attachments(monkeypatch: pytest.MonkeyPatch) -> None:
    """The attachment rules are tested apart from the measured and look checks, which have their own tests."""
    import look
    import ui_proof

    monkeypatch.setattr(look, "block_problem", _no_problem)
    monkeypatch.setattr(ui_proof, "download", _image)
    monkeypatch.setattr(ui_proof, "evidence_problem", _no_problem)


def test_unchanged_ui_needs_comparison_note_without_uploads(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = _ui_fake(
        fixture,
        body=f"UI appearance: unchanged — inspected the same dashboard, state and viewport before/after; no visible difference.\n{_UNDO}",
    )
    _patch_gh(monkeypatch, fake)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.delivery_target == "PR"
    assert not any("--method" in call for call in fake.calls)


def test_a_pr_that_changes_no_ui_file_needs_no_ui_evidence(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = FakeGitHub(
        _pull(fixture), [_check(fixture.head)], [{"filename": "README.md"}]
    )
    _patch_gh(monkeypatch, fake)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.delivery_target == "PR"
    assert not any("--method" in call for call in fake.calls)


_GH_IMAGE_BODY = (
    "Before:\n\n![before](https://github.com/user-attachments/assets/old-image)\n\n"
    "After:\n\n![after](https://github.com/user-attachments/assets/new-image)"
)


@pytest.mark.parametrize(
    ("body", "content_type"),
    [
        (_UI_BODY, "image/png"),
        (_GH_IMAGE_BODY, "image/png"),
        (_NATIVE_VIDEO_BODY, "video/mp4"),
        (_NATIVE_VIDEO_BODY_CRLF, "video/mp4"),
        (_MIXED_UI_BODY, "image/png"),
        (_UI_BODY + "\n\n" + _NATIVE_VIDEO_BODY, "image/png"),
    ],
    ids=[
        "images",
        "labelled-images",
        "native-video",
        "native-video-crlf",
        "mixed",
        "two-pairs",
    ],
)
def test_ui_changes_accept_image_video_and_mixed_attachments_that_reject_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, body: str, content_type: str
) -> None:
    isolate_attachments(monkeypatch)
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = _ui_fake(fixture, body=body)
    fake.attachment_response = f"HTTP/2 206 Partial Content\ncontent-type: {content_type}\ncontent-length: 1\ncontent-range: bytes 0-0/85098\n"
    _patch_gh(monkeypatch, fake)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.delivery_target == "PR"
    requests = [call for call in fake.calls if "--method" in call]
    assert len(requests) == body.count("user-attachments")
    assert all(
        call[:-1]
        == ("api", "--method", "GET", "--include", "--silent", "-H", "Range: bytes=0-0")
        for call in requests
    )


@pytest.mark.parametrize(
    "body",
    [
        _UI_BODY
        + "\nBefore: ![old](https://github.com/user-attachments/assets/other-old)",
        "UI appearance: unchanged — ",
        "UI appearance: unchanged — compared dashboard\nUI appearance: unchanged — compared dashboard",
        "UI appearance: unchanged — compared dashboard\n" + _UI_BODY,
        "UI appearance: unchanged — compared dashboard\n" + _NATIVE_VIDEO_BODY,
        "After: ![new](https://github.com/user-attachments/assets/new-image)",
        "Before: ![old](https://example.invalid/old)\nAfter: ![new](https://github.com/user-attachments/assets/new-image)",
        "Before: ![old](https://github.com/user-attachments/assets/same)\nAfter: ![new](https://github.com/user-attachments/assets/same)",
        "Before:\n\nhttps://github.com/user-attachments/assets/old-video",
        "![a](https://github.com/user-attachments/assets/old-image)\n\n![b](https://github.com/user-attachments/assets/new-image)",
        "Before:\n\nhttps://example.invalid/old-video\n\nAfter:\n\nhttps://github.com/user-attachments/assets/new-video",
        "Before:\n\nhttps://github.com/user-attachments/assets/old-video\n\nBefore:\n\nhttps://github.com/user-attachments/assets/extra-video\n\nAfter:\n\nhttps://github.com/user-attachments/assets/new-video",
        "Before:\n\nhttps://github.com/user-attachments/assets/old-video?query\n\nAfter:\n\nhttps://github.com/user-attachments/assets/new-video",
        "https://github.com/user-attachments/assets/old-video\n\nhttps://github.com/user-attachments/assets/new-video",
    ],
)
def test_ui_changes_reject_missing_foreign_or_duplicate_evidence(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, body: str
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = _ui_fake(fixture, body=body)
    _patch_gh(monkeypatch, fake)
    with pytest.raises(shipping.ShippingError):
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")


@pytest.mark.parametrize(
    "response",
    [
        "HTTP/2 404 Not Found\ncontent-type: image/png\ncontent-length: 10\n",
        "HTTP/2 200 OK\ncontent-type: text/plain\ncontent-length: 10\n",
        "HTTP/2 200 OK\ncontent-type: image/png\ncontent-length: 0\n",
    ],
)
def test_ui_changes_reject_unavailable_or_wrong_attachment_type(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, response: str
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = _ui_fake(fixture)
    fake.attachment_response = response
    _patch_gh(monkeypatch, fake)
    with pytest.raises(shipping.ShippingError):
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")


def test_ui_evidence_falls_back_to_a_plain_get_when_the_ranged_request_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    isolate_attachments(monkeypatch)
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = _ui_fake(fixture)
    plain = "HTTP/1.1 200 OK\ncontent-type: image/png\ncontent-length: 85098\n"

    def answer(root: Path, *args: str) -> str:
        if "Range: bytes=0-0" in args:
            fake.calls.append(args)
            raise shipping.ShippingError("gh query failed: gh: HTTP 504")
        if "--method" in args:
            fake.calls.append(args)
            return plain
        return fake(root, *args)

    monkeypatch.setattr(shipping, "gh", answer)
    assert shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    requests = [call for call in fake.calls if "--method" in call]
    assert [("-H" in call) for call in requests] == [True, False, True, False]

    plain = "HTTP/1.1 504 Gateway Timeout\n"
    with pytest.raises(shipping.ShippingError, match="assets/old-image"):
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")


def test_missing_ui_evidence_names_the_labels_and_the_upload_command(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    _patch_gh(monkeypatch, _ui_fake(fixture, body="Pictures to follow."))
    with pytest.raises(
        shipping.ShippingError, match=r"(?s)`Before:`.*`After:`.*gh pr edit .*--attach"
    ):
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")


_PICTURE = "![shot](https://github.com/user-attachments/assets/shot)"


@pytest.mark.parametrize(
    ("labels", "content", "passes"),
    [
        ("**{}**", _DIAGRAM, True),
        ("{}:", _DIAGRAM, True),
        ("{}:", "A plain note.", True),
        ("{}:", _PICTURE, False),
        ("{}: " + _PICTURE, "", False),
        ("{}:", "https://github.com/user-attachments/assets/shot", False),
        ("{}:", f"/uploads/{'a' * 32}/shot.png", False),
        ("{}: [loading state]", "", True),
        ("{}:", "<https://example.com/shot.png>", False),
    ],
    ids=[
        "bold-diagram",
        "label-diagram",
        "label-text",
        "label-picture",
        "same-line-picture",
        "label-link",
        "label-gitlab-upload",
        "label-bracketed-text",
        "label-autolink",
    ],
)
def test_bold_diagram_labels_are_no_ui_evidence_labels(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    labels: str,
    content: str,
    passes: bool,
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    note = "UI appearance: unchanged — inspected the same dashboard, state and viewport before/after; no visible difference."
    before, after = labels.format("Before"), labels.format("After")
    body = f"{note}\n{before}\n\n{content}\n{after}\n\n{content}"
    message = None if passes else "no Before/After attachments"
    _ready_outcome(fixture, _ui_fake(fixture, body=body), monkeypatch, message)


ASSET = "https://github.com/user-attachments/assets/"


def test_an_evidence_picture_counts_in_no_pair_and_the_refusal_names_its_label() -> (
    None
):
    from ship_evidence import attachment_urls

    pair = f"Before: ![Before]({ASSET}a)\nAfter: ![After]({ASSET}b)\n"
    extra = f"{pair}Evidence: ![Menu open]({ASSET}c)\n"
    assert attachment_urls(extra, ["src/App.tsx"], ["src/**"]) == [
        f"{ASSET}a",
        f"{ASSET}b",
    ]
    with pytest.raises(ValueError, match="under an `Evidence:` line"):
        attachment_urls(
            f"{pair}After: ![Menu open]({ASSET}c)\n", ["src/App.tsx"], ["src/**"]
        )


def test_he_ship_checks_name_the_evidence_label() -> None:
    from conftest import SOURCE

    text = (SOURCE / ".agents/skills/he-ship/references/checks.md").read_text()
    assert (
        "`look` judges every `After:` image. Put an extra picture under `Evidence:`; the verifier does not count it in pairs or for `look`."
        in text
    )


_ASSET = "https://github.com/user-attachments/assets/{}"


@pytest.mark.parametrize(
    ("body", "fault"),
    [
        ("Pictures to follow.", "no `Before:` picture"),
        (f"After: ![a]({_ASSET.format('one')})", "no `Before:` picture"),
        (
            (
                f"Before: ![a]({_ASSET.format('one')})\n"
                f"Before: ![b]({_ASSET.format('two')})\n"
                f"After: ![c]({_ASSET.format('three')})"
            ),
            "differ in number (2 and 1)",
        ),
        (
            f"Before: ![a]({_ASSET.format('same')})\nAfter: ![b]({_ASSET.format('same')})",
            "repeats a picture link",
        ),
    ],
    ids=["nothing", "after-only", "unequal", "repeated"],
)
def test_each_missing_picture_fault_has_its_own_message(body: str, fault: str) -> None:
    from ship_evidence import attachment_urls

    with pytest.raises(ValueError) as caught:
        attachment_urls(body, ["src/App.ts"], ["src/**"])
    message = str(caught.value)
    assert fault in message
    for other in ("no `Before:` picture", "differ in number", "repeats a picture"):
        assert (other in message) is (other in fault)
    assert "`pr-text --body-file`" in message
    assert "Once the PR exists" in message


def test_the_gitlab_hint_names_a_description_that_is_not_sent_yet() -> None:
    from ship_evidence import attachment_urls

    with pytest.raises(ValueError, match="Before the MR exists"):
        attachment_urls(
            "Pictures to follow.",
            ["src/App.ts"],
            ["src/**"],
            gitlab=("gitlab.example.com", "group/app"),
        )
