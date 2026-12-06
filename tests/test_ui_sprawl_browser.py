"""Motion habits and style sprawl that `browser measure` reads from computed styles and the page's own stylesheets."""

from pathlib import Path
from types import ModuleType

from measure_pages import found, measure_html

GUARD = "@media (prefers-reduced-motion: reduce){*{transition:none!important}}"


def motion(
    tmp_path: Path, site: str, browser: ModuleType, body: str, css: str
) -> list[str]:
    record = measure_html(tmp_path, site, browser, body, css)
    return [str(item["why"]) for item in found(record, "motion-limits")]


def test_transition_all_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=b>Save</button>"
    css = ".b{min-height:44px;transition:all .2s ease-out}" + GUARD
    assert motion(tmp_path, site, browser, body, css) == ["all"]


def test_a_bare_transition_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=b>Save</button>"
    css = ".b{min-height:44px;transition:200ms}" + GUARD
    assert motion(tmp_path, site, browser, body, css) == ["all"]


def test_a_named_property_transition_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=b>Save</button>"
    css = ".b{min-height:44px;transition:background-color .2s ease-out}" + GUARD
    assert motion(tmp_path, site, browser, body, css) == []


PULSE = "@keyframes pulse{50%{opacity:.4}}.dot{display:inline-block;width:10px;height:10px;border-radius:50%;background:#0a7;animation:pulse 1s infinite}"


def test_an_endless_pulse_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<span class=dot></span> Live"
    assert motion(tmp_path, site, browser, body, PULSE + GUARD) == ["endless"]


def test_an_endless_spinner_with_a_status_role_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<span class=dot role=status aria-label=Loading></span> Loading"
    assert motion(tmp_path, site, browser, body, PULSE + GUARD) == []


def test_motion_without_a_reduced_motion_guard_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=b>Save</button>"
    css = ".b{min-height:44px;transition:opacity .2s ease-out}"
    record = measure_html(tmp_path, site, browser, body, css)
    assert [item["rule"] for item in found(record, "motion-guard")] == ["motion-guard"]


def test_motion_with_a_reduced_motion_guard_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=b>Save</button>"
    css = ".b{min-height:44px;transition:opacity .2s ease-out}" + GUARD
    assert found(measure_html(tmp_path, site, browser, body, css), "motion-guard") == []


def test_a_page_with_no_motion_needs_no_guard(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert (
        found(measure_html(tmp_path, site, browser, "<p>Plain</p>"), "motion-guard")
        == []
    )


def scroll(tmp_path: Path, site: str, browser: ModuleType, css: str) -> list[str]:
    record = measure_html(tmp_path, site, browser, "<p>Plain</p>", css)
    return [str(item["why"]) for item in found(record, "page-scroll")]


STICKY = "<header style='position:sticky;top:0;background:#eee;padding:16px'>Bar</header><div style='height:3000px'>Long page</div>"


def sticky_scroll(
    tmp_path: Path, site: str, browser: ModuleType, css: str, body: str = STICKY
) -> list[tuple[str, str]]:
    record = measure_html(tmp_path, site, browser, body, css)
    return [
        (str(item["at"]), str(item["why"])) for item in found(record, "page-scroll")
    ]


def test_overflow_x_hidden_on_html_and_body_that_unsticks_a_header_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert sticky_scroll(tmp_path, site, browser, "html,body{overflow-x:hidden}") == [
        ("html", "overflow-x"),
        ("body", "overflow-x"),
    ]


def test_overflow_x_hidden_on_body_alone_keeps_a_header_sticky_and_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert sticky_scroll(tmp_path, site, browser, "body{overflow-x:hidden}") == []


def test_overflow_x_hidden_on_html_and_body_with_no_sticky_element_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert scroll(tmp_path, site, browser, "html,body{overflow-x:hidden}") == []


def test_a_sticky_header_in_its_own_scroll_box_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<div style='height:400px;overflow:auto'>{STICKY}</div>"
    css = "html,body{overflow-x:hidden}"
    assert sticky_scroll(tmp_path, site, browser, css, body) == []


def test_overflow_x_clip_on_body_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert scroll(tmp_path, site, browser, "body{overflow-x:clip}") == []


def test_overflow_hidden_on_html_is_found_as_a_scroll_lock(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert scroll(tmp_path, site, browser, "html{overflow:hidden}") == ["scroll-lock"]


def test_a_runtime_built_tailwind_class_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class='bg-[${tone}] p-4'>Card</div>"
    items = found(measure_html(tmp_path, site, browser, body), "runtime-class")
    assert [item["at"] for item in items] == ["Card"]


def test_a_static_arbitrary_tailwind_class_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class='bg-[#eee] p-4'>Card</div>"
    assert found(measure_html(tmp_path, site, browser, body), "runtime-class") == []


LABEL = ".tag{font-size:11px;letter-spacing:{track};text-transform:uppercase}"


def labels(
    tmp_path: Path, site: str, browser: ModuleType, track: str, count: int
) -> int:
    body = "".join(f"<p class=tag>Label {n}</p>" for n in range(count))
    css = LABEL.replace("{track}", track)
    return len(found(measure_html(tmp_path, site, browser, body, css), "micro-label"))


def test_wide_tracked_caps_micro_labels_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert labels(tmp_path, site, browser, "0.14em", 3) == 1


def test_lightly_tracked_caps_labels_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert labels(tmp_path, site, browser, "0.02em", 3) == 0


def test_two_wide_tracked_labels_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert labels(tmp_path, site, browser, "0.14em", 2) == 0


def headings(tmp_path: Path, site: str, browser: ModuleType, count: int) -> list[int]:
    body = "".join(f"<h2 class=h{n}>Heading {n}</h2>" for n in range(count))
    css = "".join(f".h{n}{{font-size:{18 + n}px}}" for n in range(count))
    record = measure_html(tmp_path, site, browser, body, css)
    return [int(str(item["count"])) for item in found(record, "heading-sprawl")]


def test_six_heading_class_sets_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert headings(tmp_path, site, browser, 6) == [6]


def test_five_heading_class_sets_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert headings(tmp_path, site, browser, 5) == []
