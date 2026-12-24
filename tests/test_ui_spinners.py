"""HE-UI-SOURCE loading states: the refusal names the shared skeleton part, and a spinner alone is no finding."""

from pathlib import Path

import pytest
from test_ui_loading import (
    KINDS,
    NO_SKELETON,
    findings,
    react_project,
    record_debt,
    ui_project,
    whole_blocks,
)
from whole_project import validate_whole_project

SHARED_SKELETON = """export function Skeleton({ className }: { className?: string }) {
  return <div className={`animate-pulse rounded ${className}`} />;
}
"""
SPINNER_SCREENS = {
    "src/ui/Skeleton.tsx": SHARED_SKELETON,
    "src/pages/Rows.tsx": """import { Skeleton } from "../ui/Skeleton";

export function Rows() {
  return <Skeleton className="h-4" />;
}
""",
    "src/ui/Spinner.tsx": """export function Spinner() {
  return <svg className="animate-spin" />;
}
""",
    "src/pages/Orders.tsx": """import { Loader2 } from "lucide-react";
import { Spinner } from "../ui/Spinner";

export function Orders({ saving, syncing }: Props) {
  return (
    <main>
      <Loader2 className="size-4 animate-spin" />
      {syncing && <Spinner />}
      <button type="submit" onClick={async () => { await save(); }}>
        {saving && <Spinner />}
        Save
      </button>
      <Button size="icon">
        <RefreshCw className="animate-spin" />
      </Button>
      {/* <Spinner /> was here */}
    </main>
  );
}
""",
    "src/ui/RefreshButton.tsx": """export function RefreshButton() {
  return <Pressable><RefreshCw className="animate-spin" /></Pressable>;
}
""",
    "src/ui/sonner.tsx": """export const icons = { loading: <Loader2 className="animate-spin" /> };
""",
    "src/pages/Orders.test.tsx": """export const probe = <Spinner />;
""",
}
DART_SPINNERS = {
    "lib/ui/list_skeleton.dart": """class ListSkeleton extends StatelessWidget {
  Widget build(BuildContext context) => const SizedBox(height: 16);
}
""",
    "lib/screens/plots.dart": """class Plots extends StatelessWidget {
  Widget build(BuildContext context) => Column(children: [
    const ListSkeleton(),
    const CircularProgressIndicator(),
    CircularProgressIndicator(value: done / total),
    FilledButton(onPressed: save, child: const CircularProgressIndicator()),
  ]);
}
""",
}


def test_a_spinner_alone_is_no_loading_finding() -> None:
    assert findings(SPINNER_SCREENS) == []
    assert findings(DART_SPINNERS) == []


def test_a_spinner_is_no_finding_in_a_project_with_no_shared_skeleton_part() -> None:
    files = {
        name: text
        for name, text in SPINNER_SCREENS.items()
        if name != "src/ui/Skeleton.tsx" and name != "src/pages/Rows.tsx"
    }
    assert findings(files) == []
    assert findings(files | {"src/ui/Skeleton.tsx": SHARED_SKELETON}) == []
    screen = DART_SPINNERS["lib/screens/plots.dart"].replace("ListSkeleton(),", "")
    assert findings(DART_SPINNERS | {"lib/screens/plots.dart": screen}) == []


def refusal(root: Path) -> str:
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    return str(error.value)


def test_the_loading_refusal_names_the_shared_skeleton_part_and_its_file(
    tmp_path: Path,
) -> None:
    shared = {
        "src/ui/Skeleton.tsx": SHARED_SKELETON,
        "src/pages/Rows.tsx": SPINNER_SCREENS["src/pages/Rows.tsx"],
    }
    named = "shared skeleton part is `Skeleton` in src/ui/Skeleton.tsx"
    for folder in ("with-part", "without"):
        (tmp_path / folder).mkdir()
    project = ui_project(tmp_path / "with-part", KINDS["react"][0] | shared)
    assert named in refusal(project)
    assert "shared skeleton part is" not in refusal(react_project(tmp_path / "without"))


def test_recorded_loading_findings_stay_old_when_a_shared_skeleton_part_appears(
    tmp_path: Path,
) -> None:
    root = react_project(tmp_path)
    record_debt(root)
    (root / "src/ui").mkdir(exist_ok=True)
    (root / "src/ui/Skeleton.tsx").write_text(SHARED_SKELETON)
    (root / "src/pages/Rows.tsx").write_text(SPINNER_SCREENS["src/pages/Rows.tsx"])
    assert not any(NO_SKELETON in block for block in whole_blocks(root))


def spinner_project(files: dict[str, str]) -> dict[str, str]:
    shared = ("src/ui/Skeleton.tsx", "src/pages/Rows.tsx")
    return {name: SPINNER_SCREENS[name] for name in shared} | files


SPIN = '<Loader2 className="animate-spin" />'


def test_a_page_loader_that_shows_a_spinner_is_no_finding() -> None:
    files = {
        "src/ui/PageLoader.tsx": f"export function PageLoader() {{\n  return {SPIN};\n}}\n",
        "src/ui/FileUploader.tsx": f"export function FileUploader() {{\n  return {SPIN};\n}}\n",
        "src/ui/loader.tsx": f"export function Loader() {{\n  return {SPIN};\n}}\n",
        "src/ui/DataLoader.tsx": "export function DataLoader() {\n  return <Skeleton />;\n}\n",
        "src/pages/Home.tsx": """export function Home() {
  return (
    <main>
      <PageLoader />
      <DataLoader />
      <FileUploader />
      <button>{busy && <PageLoader />}</button>
    </main>
  );
}
""",
    }
    assert findings(spinner_project(files)) == []


def test_a_spinner_in_an_icon_value_is_no_finding() -> None:
    files = {
        "src/pages/Save.tsx": f"""export function Save() {{
  const icon = saving ? {SPIN} : <SaveIcon />;
  return (
    <main>
      <Button>{{icon}} Save</Button>
      <motion.button>{{saving && <Spinner />}}</motion.button>
      <DropdownMenuItem>{{saving && <Spinner />}} Archive</DropdownMenuItem>
      <Menu.Item>{{saving && <Spinner />}}</Menu.Item>
    </main>
  );
}}
""",
        "src/pages/Loose.tsx": f"""export function Loose() {{
  const icon = {SPIN};
  return (
    <main>
      <Button>{{icon}}</Button>
      {{icon}}
    </main>
  );
}}
""",
    }
    assert findings(spinner_project(files)) == []


def test_a_spinner_in_place_of_a_button_is_no_finding() -> None:
    swaps = """export function Save() {
  return (
    <main>
      {isSaving ? <Spinner /> : <Button onClick={save}>Save</Button>}
      {!isSaving ? (
        <button onClick={save}>Save</button>
      ) : (
        <Spinner />
      )}
      {isSaving ? <Spinner /> : <Rows />}
      {isSaving ? <p>Saving your work <Spinner /></p> : <Button>Save</Button>}
    </main>
  );
}
"""
    files = spinner_project({"src/pages/Save.tsx": swaps})
    assert findings(files) == []
    dart = """class Save extends StatelessWidget {
  Widget build(BuildContext context) => Column(children: [
    isSaving ? const CircularProgressIndicator() : FilledButton(onPressed: save, child: label),
    isSaving ? const CircularProgressIndicator() : const Plots(),
  ]);
}
"""
    assert findings({**DART_SPINNERS, "lib/screens/save.dart": dart}) == []


def test_a_spinner_beside_other_parts_is_no_finding() -> None:
    page = """export function Orders() {
  return (
    <main>
      {user ? (
        <Panel>
          {!rows && <Spinner />}
          <Rows rows={rows} />
        </Panel>
      ) : (
        <Button onClick={signIn}>Sign in</Button>
      )}
      {user ? <Rows head={<Spinner />} /> : <Button>Sign in</Button>}
      {user ? <Spinner><Rows rows={rows} /></Spinner> : <Button>Sign in</Button>}
      {isSaving ? <Loader2 className="animate-spin" /> : <Button>Save</Button>}
      {isSaving ? <Spinner></Spinner> : <Button>Save</Button>}
    </main>
  );
}
"""
    files = spinner_project({"src/pages/Orders.tsx": page})
    assert findings(files) == []
    dart = """class Orders extends StatelessWidget {
  Widget build(BuildContext context) => session == null
      ? FilledButton(onPressed: signIn, child: label)
      : Column(children: [
          if (rows == null) const CircularProgressIndicator(),
          RowList(rows),
        ]);
  Widget save(BuildContext context) => isSaving
      ? const CircularProgressIndicator()
      : FilledButton(onPressed: save, child: label);
}
"""
    assert findings({**DART_SPINNERS, "lib/screens/orders.dart": dart}) == []
