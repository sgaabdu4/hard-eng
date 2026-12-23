import json
from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app
from ui_measure import LIMITS

role = app.role
HOLD_MS = 4 * LIMITS["action_quiet_ms"]
# Only the settle step reads the navigation entry, so a hold outlasts its quiet window.
SETTLE_STARTS = """
const settleStarts = new Promise((started) => {
  const entries = performance.getEntriesByType.bind(performance);
  performance.getEntriesByType = (type) => {
    if (type === "navigation") started();
    return entries(type);
  };
});
"""
HOLDS = {
    "open": """
const older = indexedDB.open("account", 2);
older.onsuccess = () => {
  settleStarts.then(() => setTimeout(() => older.result.close(), HOLD_MS));
  WRITE
};
""",
    "transaction": """
let until = Infinity;
settleStarts.then(() => { until = performance.now() + HOLD_MS; });
const held = indexedDB.open("hold", 1);
held.onupgradeneeded = () => held.result.createObjectStore("rows");
held.onsuccess = () => {
  const transaction = held.result.transaction("rows", "readwrite");
  const rows = transaction.objectStore("rows");
  const spin = () => { if (performance.now() < until) rows.count().onsuccess = spin; };
  spin();
  transaction.oncomplete = () => { WRITE };
};
""",
}
LOGIN_WHEN_SIGNED_OUT = """
const shown = show;
show = (signed) => (signed ? shown(true) : location.replace("/login"));
"""


def held_write(hold: str, then: str) -> str:
    write = app.write_account(app.TOKEN, then, '"x"')
    mark, _, write = write.partition("\n")
    assert "earlyShell" in mark
    held = HOLDS[hold].replace("HOLD_MS", str(HOLD_MS)).replace("WRITE", write)
    return SETTLE_STARTS + held


@pytest.mark.parametrize("hold", sorted(HOLDS))
@pytest.mark.parametrize("cookie", [True, False], ids=["cookie", "indexeddb"])
def test_signin_waits_for_an_indexeddb_write_in_flight(
    tmp_path: Path, browser: ModuleType, role: Path, cookie: bool, hold: str
) -> None:
    then = app.move_to("/app.html")
    read = app.IDB_READ.replace("262144", "1")
    if cookie:
        then = 'document.cookie = "fixture=signed; Path=/";' + then
        read = 'show(document.cookie.includes("fixture=signed"));'
    app.login_page(tmp_path, held_write(hold, then))
    app.account_page(tmp_path, LOGIN_WHEN_SIGNED_OUT + read)
    assert app.signin(browser, tmp_path) == 0
    saved = json.loads(role.read_text())
    assert app.TOKEN in json.dumps(saved[app.COPY])
    if cookie:
        assert [item["name"] for item in saved["cookies"]] == ["fixture"]
