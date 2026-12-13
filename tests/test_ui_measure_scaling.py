"""The measure script does about the same work for each element on a page 4 times larger."""

import json
from pathlib import Path
from types import ModuleType

from test_browser import page, session
from ui_measure import measure_script

COUNT_WORK = """(() => {
window.__heWork = 0;
for (const [owner, name] of [[Node.prototype, "compareDocumentPosition"], [Node.prototype, "contains"], [Element.prototype, "getBoundingClientRect"], [window, "getComputedStyle"]]) {
  const real = owner[name];
  owner[name] = function (...args) { window.__heWork++; return real.apply(this ?? window, args); };
}
})()"""


def rows(count: int) -> str:
    return (
        "<ul>"
        + "".join(
            f"<li><span>Item {i}</span> <button>Edit {i}</button></li>"
            for i in range(count)
        )
        + "</ul>"
    )


def work(browser: ModuleType, root: Path, url: str) -> int:
    tool, folder, name = browser.ensure_tool(), browser.output_folder(root), session()
    try:
        for step in (("open", url), ("set", "viewport", "390", "844")):
            browser.require(browser.run_tool(tool, folder, name, *step))
        browser.require(
            browser.run_tool(tool, folder, name, "eval", "--stdin", text=COUNT_WORK)
        )
        script = measure_script()
        browser.require(
            browser.run_tool(tool, folder, name, "eval", "--stdin", text=script)
        )
        reply = browser.run_tool(tool, folder, name, "eval", "window.__heWork")
        return int(json.loads(browser.require(reply)))
    finally:
        browser.run_tool(tool, folder, name, "close")


def test_the_measure_work_grows_in_step_with_the_page(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(tmp_path, "small.html", rows(150))
    page(tmp_path, "large.html", rows(600))
    small = work(browser, tmp_path, f"{site}/small.html")
    large = work(browser, tmp_path, f"{site}/large.html")
    assert large <= 5 * small, (small, large)
