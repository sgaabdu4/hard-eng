"""HE-UI-SOURCE drag rules: hand-written drags and reorders need a maintained library, and no list traps scrolling."""

import json
from pathlib import Path

import pytest
from comments import ui_source_check
from conftest import git
from test_quick_dart_analysis import write_parts as write
from ui_drag import drag_findings, motion_files

HAND_DRAG = """export function PhotoList() {
  const [dragging, setDragging] = useState(null);
  return <ul onPointerMove={(event) => {
    if (!dragging) return;
    dragging.el.style.transform = `translate(0, ${event.clientY - dragging.y}px)`;
  }} onPointerUp={() => onReorder(dragging.from, dragging.over)} />;
}
"""


def package(dependencies: dict[str, str]) -> str:
    return json.dumps({"name": "app", "dependencies": dependencies})


def added(text: str) -> list[tuple[int, str]]:
    return list(enumerate(text.splitlines(), 1))


def findings(root: Path, files: dict[str, str]) -> list[str]:
    write(root, files)
    return drag_findings(
        root, {name: added(text) for name, text in files.items() if "." in name}
    )


def test_hand_drag_without_a_library_fails(tmp_path: Path) -> None:
    write(tmp_path, {"package.json": package({"react": "19.2.0"})})
    found = findings(tmp_path, {"src/PhotoList.tsx": HAND_DRAG})
    assert len(found) == 1
    assert "src/PhotoList.tsx:3" in found[0]
    assert "maintained drag library" in found[0]


@pytest.mark.parametrize(
    "library",
    [
        "@dnd-kit/react",
        "@dnd-kit/core",
        "@atlaskit/pragmatic-drag-and-drop",
        "sortablejs",
    ],
)
def test_hand_drag_with_a_library_passes(tmp_path: Path, library: str) -> None:
    write(tmp_path, {"package.json": package({library: "1.0.0"})})
    assert findings(tmp_path, {"src/PhotoList.tsx": HAND_DRAG}) == []


def test_a_library_in_the_workspace_root_passes(tmp_path: Path) -> None:
    write(
        tmp_path,
        {
            "package.json": package({"@dnd-kit/react": "0.5.3"}),
            "apps/web/package.json": package({"react": "19.2.0"}),
        },
    )
    assert findings(tmp_path, {"apps/web/src/PhotoList.tsx": HAND_DRAG}) == []


@pytest.mark.parametrize(
    "text",
    [
        HAND_DRAG.replace("event.clientY - dragging.y", "dragging.offset"),
        HAND_DRAG.replace("style.transform = `translate(0, ", "dataset.y = `(").replace(
            "px)`", "`"
        ),
        HAND_DRAG.replace("dragging", "drawing").replace("Dragging", "Drawing"),
        HAND_DRAG.replace("onReorder(dragging.from, dragging.over)", "onPull(0)"),
    ],
    ids=["no coordinates", "no position write", "no drag word", "no reorder"],
)
def test_one_part_missing_from_a_hand_drag_passes(tmp_path: Path, text: str) -> None:
    write(tmp_path, {"package.json": package({})})
    assert findings(tmp_path, {"src/Canvas.tsx": text}) == []


@pytest.mark.parametrize(
    ("name", "handler"),
    [
        ("src/List.vue", '<li @pointermove="move">'),
        ("src/List.vue", '<li v-on:touchmove="move">'),
        ("src/List.svelte", "<li on:mousemove={move}>"),
        ("src/List.svelte", "<li onpointermove={move}>"),
        ("src/list.component.html", '<li (pointermove)="move($event)">'),
        ("src/list.ts", "@HostListener('pointermove', ['$event'])"),
        ("src/list.js", "item.addEventListener('pointermove', move);"),
        ("src/List.jsx", "<li onTouchMove={move}>"),
    ],
)
def test_each_framework_move_handler_hits(
    tmp_path: Path, name: str, handler: str
) -> None:
    body = (
        f"{handler}\n"
        "function move(event) { if (dragItem) dragItem.style.top = event.clientY + 'px'; }\n"
        "function drop(to) { items.splice(to, 0, dragItem); }\n"
    )
    write(tmp_path, {"package.json": package({})})
    found = findings(tmp_path, {name: body})
    assert [item.split(": ", 1)[0] for item in found] == [f"{name}:1"]


@pytest.mark.parametrize(
    ("name", "text", "line"),
    [
        ("src/list.css", ".photo-list {\n  touch-action: none;\n}\n", 2),
        ("src/list.css", ".grid > li { touch-action: none; }\n", 1),
        ("src/List.tsx", '<li className="photo touch-none">\n', 1),
        ("src/List.tsx", "<li style={{ touchAction: 'none' }}>\n", 1),
        ("src/list.css", ".sortable-list {\n  scroll-behavior: smooth;\n}\n", 2),
        ("src/List.tsx", '<ul className="sortable-list scroll-smooth">\n', 1),
        ("src/List.tsx", '<li\n  key={id}\n  style={{ touchAction: "none" }}\n>\n', 3),
        ("src/List.tsx", '<li\n  className="photo touch-none"\n>\n', 2),
        (
            "src/List.tsx",
            "<li\n"
            + "".join(f"  data-p{n}={{p{n}}}\n" for n in range(12))
            + '  className="touch-none"\n>\n',
            14,
        ),
    ],
)
def test_scroll_trap_on_a_list_fails(
    tmp_path: Path, name: str, text: str, line: int
) -> None:
    found = findings(tmp_path, {name: text})
    assert [item.split(": ", 1)[0] for item in found] == [f"{name}:{line}"]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("src/list.css", ".drag-handle {\n  touch-action: none;\n}\n"),
        ("src/List.tsx", '<button className="grip touch-none">\n'),
        ("src/List.tsx", '<li className="photo touch-manipulation">\n'),
        ("src/chart.css", ".chart-canvas { touch-action: none; }\n"),
        ("src/page.css", "html {\n  scroll-behavior: smooth;\n}\n"),
        ("src/Chat.tsx", '<ul className="message-list scroll-smooth">\n'),
        (
            "src/lists.css",
            ".sortable-list { display: grid; }\n.message-list {\n  scroll-behavior: smooth;\n}\n",
        ),
        ("src/List.tsx", '<button className="sortable-handle scroll-smooth">\n'),
    ],
)
def test_scroll_rule_on_a_handle_or_page_passes(
    tmp_path: Path, name: str, text: str
) -> None:
    assert findings(tmp_path, {name: text}) == []


REORDER = """class PhotoGrid extends StatefulWidget {
  Widget build(BuildContext context) => GestureDetector(
    onPanUpdate: (details) => setState(() => offset += details.delta),
  );
  void drop(int from, int to) {
    final photo = photos.removeAt(from);
    photos.insert(to, photo);
  }
}
"""


def test_flutter_hand_reorder_fails(tmp_path: Path) -> None:
    write(
        tmp_path,
        {"pubspec.yaml": "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n"},
    )
    found = findings(tmp_path, {"lib/photo_grid.dart": REORDER})
    assert [item.split(": ", 1)[0] for item in found] == ["lib/photo_grid.dart:3"]
    assert "ReorderableListView" in found[0]


@pytest.mark.parametrize(
    ("pubspec", "text"),
    [
        ("", REORDER.replace("GestureDetector(", "ReorderableListView(")),
        ("  reorderable_grid: ^1.0.13\n", REORDER),
        ("", REORDER.replace("photos.insert(to, photo);", "")),
    ],
    ids=["sdk widget", "reorder package", "no reorder"],
)
def test_flutter_reorder_with_a_widget_or_package_passes(
    tmp_path: Path, pubspec: str, text: str
) -> None:
    write(
        tmp_path,
        {
            "pubspec.yaml": f"name: app\ndependencies:\n  flutter:\n    sdk: flutter\n{pubspec}"
        },
    )
    assert findings(tmp_path, {"lib/photo_grid.dart": text}) == []


def test_a_class_named_reorderable_is_no_reorder_widget(tmp_path: Path) -> None:
    write(tmp_path, {"pubspec.yaml": "name: app\n"})
    for text in (
        REORDER.replace("class PhotoGrid", "class ReorderablePhotoGrid"),
        "// A pan, not ReorderableListView, keeps the grid.\n" + REORDER,
        "// ReorderableListView.builder(...) only handles lists.\n" + REORDER,
    ):
        found = findings(tmp_path, {"lib/photo_grid.dart": text})
        assert [item.split(":", 2)[1] for item in found] == [
            str(text.splitlines().index(REORDER.splitlines()[2]) + 1)
        ]


SORTABLE_ROW = """export function PhotoRow({ photo }) {
  const { ref } = useSortable({ id: photo.id, index: photo.index });
  return (
    <li ref={ref} className="photo-row">
      <img src={photo.url} alt="" />
      <textarea value={photo.caption} />
    </li>
  );
}
"""


@pytest.mark.parametrize(
    ("name", "text", "line"),
    [
        ("src/PhotoRow.tsx", SORTABLE_ROW, 6),
        (
            "src/PhotoRow.tsx",
            SORTABLE_ROW.replace("const { ref }", "const sortable").replace(
                "ref={ref}", "ref={sortable.setNodeRef}"
            ),
            6,
        ),
        (
            "src/PhotoRow.tsx",
            SORTABLE_ROW.replace(
                "const { ref }", "const { setNodeRef: bindRow }"
            ).replace("ref={ref}", "ref={bindRow}"),
            6,
        ),
        (
            "src/PhotoRow.tsx",
            '<li draggable="true">\n  <span>{name}</span>\n  <input value={name} />\n</li>\n',
            3,
        ),
        (
            "src/PhotoRow.tsx",
            "<li draggable>\n  <ControlInput value={caption} />\n</li>\n",
            2,
        ),
        (
            "src/PhotoList.vue",
            (
                '<VueDraggable v-model="photos">\n  <div v-for="p in photos">\n'
                '    <input v-model="p.caption">\n  </div>\n</VueDraggable>\n'
            ),
            3,
        ),
        (
            "lib/photos.dart",
            (
                "ReorderableListView.builder(\n  itemBuilder: (context, i) => ListTile(\n"
                "    key: ValueKey(i),\n    title: TextField(controller: captions[i]),\n  ),\n)\n"
            ),
            4,
        ),
        (
            "src/PhotoRow.tsx",
            '<li\n  ref={setNodeRef}\n  className="photo-row"\n>\n  <input value={name} />\n</li>\n',
            5,
        ),
        (
            "src/PhotoRow.tsx",
            SORTABLE_ROW.replace(
                "const { ref }", "const {\n    setNodeRef: rowRef,\n  }"
            ).replace("ref={ref}", "ref={rowRef}"),
            8,
        ),
        (
            "src/PhotoRow.tsx",
            "<li\n"
            + "".join(f"  data-p{n}={{p{n}}}\n" for n in range(10))
            + "  ref={setNodeRef}\n>\n  <textarea value={caption} />\n</li>\n",
            14,
        ),
    ],
)
def test_a_text_field_inside_a_draggable_item_fails(
    tmp_path: Path, name: str, text: str, line: int
) -> None:
    write(tmp_path, {"package.json": package({"@dnd-kit/react": "0.5.3"})})
    found = findings(tmp_path, {name: text})
    assert [item.split(": ", 1)[0] for item in found] == [f"{name}:{line}"]
    assert "dialog" in found[0]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            "src/PhotoRow.tsx",
            SORTABLE_ROW.replace(
                "<textarea value={photo.caption} />", "<CaptionButton />"
            ),
        ),
        (
            "src/List.tsx",
            '<form>\n  <input value={title} />\n</form>\n<li draggable="true">\n  <span>{name}</span>\n</li>\n',
        ),
        (
            "src/List.tsx",
            '<li draggable="true">\n  <input type="checkbox" checked={done} />\n</li>\n',
        ),
        ("src/List.tsx", "<li draggable={false}>\n  <input value={name} />\n</li>\n"),
        (
            "src/PhotoRow.tsx",
            SORTABLE_ROW.replace("<textarea value={photo.caption} />", "")
            + "export const Search = () => (\n  <form ref={formRef}>\n    <input value={q} />\n  </form>\n);\n",
        ),
        (
            "lib/photos.dart",
            (
                "ReorderableListView(\n  header: TextField(controller: search),\n"
                "  onReorder: move,\n  children: tiles,\n)\n"
            ),
        ),
    ],
    ids=[
        "no field",
        "field outside the item",
        "checkbox",
        "not draggable",
        "field under another ref",
        "field in the list header",
    ],
)
def test_a_draggable_item_without_a_text_field_passes(
    tmp_path: Path, name: str, text: str
) -> None:
    write(tmp_path, {"package.json": package({"@dnd-kit/react": "0.5.3"})})
    assert findings(tmp_path, {name: text}) == []


def test_a_field_added_into_an_old_draggable_item_fails(tmp_path: Path) -> None:
    write(tmp_path, {"package.json": package({}), "src/PhotoRow.tsx": SORTABLE_ROW})
    found = drag_findings(
        tmp_path, {"src/PhotoRow.tsx": [(6, SORTABLE_ROW.splitlines()[5])]}
    )
    assert [item.split(": ", 1)[0] for item in found] == ["src/PhotoRow.tsx:6"]


def test_a_sensor_list_without_the_keyboard_sensor_fails(tmp_path: Path) -> None:
    text = "const sensors = useSensors(\n  useSensor(PointerSensor),\n);\n"
    found = findings(tmp_path, {"src/PhotoList.tsx": text})
    assert [item.split(": ", 1)[0] for item in found] == ["src/PhotoList.tsx:1"]
    assert "KeyboardSensor" in found[0]
    keyed = text.replace(
        "useSensor(PointerSensor),",
        "useSensor(PointerSensor),\n  useSensor(KeyboardSensor, { coordinateGetter }),",
    )
    assert findings(tmp_path, {"src/PhotoList.tsx": keyed}) == []


def test_removing_a_move_handler_is_not_a_second_finding(tmp_path: Path) -> None:
    text = HAND_DRAG + "handle.removeEventListener('pointermove', move);\n"
    write(tmp_path, {"package.json": package({})})
    assert len(findings(tmp_path, {"src/PhotoList.tsx": text})) == 1


def test_tests_and_comments_are_exempt(tmp_path: Path) -> None:
    write(tmp_path, {"package.json": package({})})
    assert findings(tmp_path, {"src/PhotoList.test.tsx": HAND_DRAG}) == []
    assert (
        findings(
            tmp_path, {"src/list.css": "/* .photo-list { touch-action: none; } */\n"}
        )
        == []
    )


def test_the_quick_check_refuses_a_hand_drag(tmp_path: Path) -> None:
    write(tmp_path, {"package.json": package({}), "src/PhotoList.tsx": HAND_DRAG})
    with pytest.raises(ValueError, match="HE-UI-SOURCE: Added drag code") as raised:
        ui_source_check(tmp_path, {"src/PhotoList.tsx": added(HAND_DRAG)})
    assert "src/PhotoList.tsx:3" in str(raised.value)


def test_a_line_the_ui_rules_refuse_stops_before_the_drag_scan(
    tmp_path: Path,
) -> None:
    text = HAND_DRAG + 'const lift = <i className="transition-all" />;\n'
    write(tmp_path, {"package.json": package({}), "src/PhotoList.tsx": text})
    with pytest.raises(ValueError, match="transition") as raised:
        ui_source_check(tmp_path, {"src/PhotoList.tsx": added(text)})
    assert "Added drag code" not in str(raised.value)


def test_a_generated_file_is_not_judged(tmp_path: Path) -> None:
    git(tmp_path, "init", "-q")
    write(
        tmp_path,
        {
            "package.json": package({}),
            ".gitattributes": "src/gen/PhotoList.tsx linguist-generated\n",
        },
    )
    assert findings(tmp_path, {"src/gen/PhotoList.tsx": HAND_DRAG}) == []


def patch(*added_lines: str) -> str:
    return "@@ -1,1 +1,2 @@\n" + "".join(f"+{line}\n" for line in added_lines)


@pytest.mark.parametrize(
    ("name", "line"),
    [
        ("src/app.css", "@keyframes lift { from { scale: 1; } to { scale: 1.05; } }"),
        ("src/app.css", ".hero { animation: lift 0.7s ease-out both; }"),
        ("src/Card.tsx", "const lifted = { animation: 'lift 200ms ease-out' };"),
        ("src/Card.tsx", "<Swipeable onSwipeLeft={archive}>"),
        ("src/Photo.tsx", '<li className="animate-bounce">'),
        (
            "src/Photo.tsx",
            "item.animate([{ translate: from }, { translate: '0 0' }], 200);",
        ),
        ("src/Photo.tsx", "<li onPointerMove={moveDragged}>"),
        ("src/Photo.tsx", "const { ref } = useSortable({ id, index });"),
        ("src/Card.tsx", "<div onTouchStart={start} onTouchMove={follow}>"),
        ("src/app.css", ".toast { animation: 200ms ease-out fade-in; }"),
        ("src/app.css", ".toast { animation: fade-in var(--motion-fast) ease-out; }"),
        ("src/app.css", ".toast { animation-duration: var(--motion-fast); }"),
        ("src/app.css", ".row { animation-duration: 0s, var(--highlight-time); }"),
        ("src/app.css", ".toast { animation: fade var( --motion-fast ); }"),
        ("src/app.css", ".logo { animation: logo-spin 8s linear infinite; }"),
        ("src/app.css", "@keyframes pulse {"),
        ("src/app.css", "@keyframes loader-exit {"),
        ("src/app.css", "@keyframes logo-spin {"),
        ("src/app.css", ".toast { -webkit-animation: fade-in 200ms ease-out; }"),
        ("src/app.css", ".toast { -webkit-animation-duration: var(--motion-fast); }"),
        ("src/Card.tsx", "const faded = { animationDuration: 'var(--motion-fast)' };"),
        ("src/app.css", "@keyframes spinner-exit {"),
        ("src/app.css", ".news { animation: 20s linear infinite marquee; }"),
        ("src/app.css", ".slides { animation: 4s ease-in-out infinite ping-pong; }"),
        ("src/app.css", ".cta { animation: 2s ease-in-out infinite attention-pulse; }"),
        (
            "src/app.css",
            ".ticker { animation: 20s linear infinite marquee, 2s ease-in-out infinite pulse; }",
        ),
        ("lib/photo.dart", "final controller = AnimationController(vsync: this);"),
        ("lib/photo.dart", "child: Dismissible(key: key, child: tile),"),
        ("Sources/App/Photo.swift", "withAnimation { lifted = true }"),
    ],
)
def test_a_motion_line_needs_a_recording(name: str, line: str) -> None:
    assert motion_files([(name, patch(line))]) == [name]


@pytest.mark.parametrize(
    ("name", "line"),
    [
        ("src/app.css", ".card { transition: background-color 150ms; }"),
        ("src/Photo.tsx", '<span className="animate-spin" aria-hidden />'),
        ("src/app.css", ".spinner { animation: 1s linear infinite spin; }"),
        ("src/app.css", ".spinner { animation: spin 1s linear infinite; }"),
        ("src/Spinner.tsx", "  animation: '1s linear infinite spin',"),
        ("src/app.css", ".spinner { animation: 1s steps(12, end) infinite spin; }"),
        ("src/app.css", "@keyframes spin { to { transform: rotate(360deg); } }"),
        ("src/app.css", "@keyframes loader-spin {"),
        ("src/theme.css", "  --toast-animation: var(--motion-fast);"),
        ("src/theme.css", "  --toast-animation-duration: var(--motion-fast);"),
        (
            "src/Card.tsx",
            "<p style={{ animationDuration: '0s', color: 'var(--muted-fg)' }}>",
        ),
        (
            "src/app.css",
            "@media (prefers-reduced-motion: reduce) { * { animation-duration: 0.0s; } }",
        ),
        ("src/README.md", "row.animate([{ opacity: 0 }, { opacity: 1 }], 200);"),
        ("src/Photo.tsx", "// item.animate() runs on drop"),
        ("src/Photo.test.tsx", "<li onPointerMove={move}>"),
        ("lib/l10n/app_en.dart", "'Swipe down from the top right, then tap +.';"),
        ("src/photo.css", ".hero { animation: none; }"),
        ("src/Fade.tsx", "function fade<T>(shown: boolean, animation: T): T {"),
        ("lib/route.dart", ") => PageTransition(animation: animation, child: child),"),
        ("src/Tip.tsx", "<span onPointerMove={placeTooltip}>"),
        ("src/Photo.tsx", "row.removeEventListener('pointermove', onDrag);"),
    ],
)
def test_a_line_without_new_motion_needs_no_recording(name: str, line: str) -> None:
    assert motion_files([(name, patch(line))]) == []


def test_removed_motion_needs_no_recording() -> None:
    assert motion_files([("src/app.css", "@@ -1 +0,0 @@\n-@keyframes lift {}\n")]) == []


def test_ship_refuses_a_motion_change_whose_after_holds_no_video(
    tmp_path: Path,
) -> None:
    from ui_proof import ship_problem

    write(tmp_path, {"src/app.css": "@keyframes lift { to { scale: 1.05; } }\n"})
    files: list[dict[str, object]] = [
        {
            "filename": "src/app.css",
            "status": "modified",
            "patch": patch("@keyframes lift { to { scale: 1.05; } }"),
        }
    ]
    stills = ship_problem(tmp_path, "HEAD", "", files, ["src/**"], "", [], "main")
    assert stills is not None
    assert "src/app.css" in stills
    assert "video" in stills
    recorded = ship_problem(
        tmp_path, "HEAD", "", files, ["src/**"], "", [], "main", videos=1
    )
    assert recorded is None or "video of it moving" not in recorded


def test_ship_refuses_motion_in_a_script_helper(tmp_path: Path) -> None:
    from ui_proof import ship_problem

    line = "export const rise = (row) => row.animate([{ opacity: 0 }, { opacity: 1 }], 200);"
    write(tmp_path, {"src/rowMotion.ts": line + "\n"})
    files: list[dict[str, object]] = [
        {"filename": "src/rowMotion.ts", "status": "added", "patch": patch(line)}
    ]
    stills = ship_problem(tmp_path, "HEAD", "", files, ["src/**"], "", [], "main")
    assert stills is not None
    assert "src/rowMotion.ts" in stills
    assert "video" in stills
