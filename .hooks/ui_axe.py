"""The axe run's checks as measure rules: each check a rule key, and one finding for each element."""

import json

AXE_TAGS = "wcag2a,wcag2aa,wcag21a,wcag21aa,wcag22aa"
AXE_NAMES = {
    "color-contrast": "contrast",
    "target-size": "link-size",
    "button-name": "label",
    "input-button-name": "label",
    "link-name": "label",
    "label": "label",
    "select-name": "label",
    "image-alt": "label",
}


def axe_findings(output: str) -> list[dict[str, object]]:
    """The violations of an axe run, one finding for each element; an element inside a frame keeps the frame selectors as `frames`."""
    data = json.loads(output[output.index("{") :])["data"]
    return [
        {
            "rule": AXE_NAMES.get(item["id"], "axe"),
            "at": ", ".join(node["target"][-1:]),
            "check": item["id"],
            **({"frames": node["target"][:-1]} if len(node["target"]) > 1 else {}),
        }
        for item in data["violations"]
        for node in item["nodes"]
    ]


def readable_frames_script(paths: list[list[str]]) -> str:
    """For each frame path, whether the page can read every frame on it; a cross-origin frame is one opaque box."""
    return (
        f"JSON.stringify({json.dumps(paths)}.map((path) => {{ let doc = document; "
        "for (const selector of path) { let inner = null; "
        "try { inner = doc.querySelector(selector)?.contentDocument; } catch { inner = null; } "
        "if (!inner) return false; doc = inner; } return true; }))"
    )
