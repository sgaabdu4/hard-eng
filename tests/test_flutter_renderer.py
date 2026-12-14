"""HE-UI-SOURCE: a changed Flutter platform file that turns the Impeller renderer off fails the quick check."""

from pathlib import Path

import pytest
from comments import ui_source_check

MANIFEST = "android/app/src/main/AndroidManifest.xml"
PLIST = "macos/Runner/Info.plist"
LINUX = "linux/runner/my_application.cc"
WINDOWS = "windows/runner/main.cpp"
OFF = {
    "android": (
        MANIFEST,
        (
            "<manifest>\n  <application>\n    <meta-data\n"
            '        android:name="io.flutter.embedding.android.EnableImpeller"\n'
            '        android:value="false" />\n  </application>\n</manifest>\n'
        ),
        4,
    ),
    "plist": (
        PLIST,
        "<plist>\n<dict>\n  <key>FLTEnableImpeller</key>\n  <false />\n</dict>\n</plist>\n",
        3,
    ),
    "linux": (
        LINUX,
        (
            "static void activate() {\n  g_autoptr(FlDartProject) project = fl_dart_project_new();\n"
            "  fl_dart_project_set_enable_impeller(project, FALSE);\n}\n"
        ),
        3,
    ),
    "windows": (
        WINDOWS,
        (
            'int main() {\n  flutter::DartProject project(L"data");\n'
            "  project.set_impeller_switch(flutter::ImpellerSwitch::Disabled);\n}\n"
        ),
        3,
    ),
    "android-single-quotes": (
        MANIFEST,
        (
            "<manifest>\n<meta-data android:value='false'"
            " android:name='io.flutter.embedding.android.EnableImpeller' />\n</manifest>\n"
        ),
        2,
    ),
    "linux-cast": (
        LINUX,
        "fl_dart_project_set_enable_impeller(FL_DART_PROJECT(project), FALSE);\n",
        1,
    ),
}
ON = {
    "windows-compare": (
        WINDOWS,
        "bool off = project.impeller_switch() == flutter::ImpellerSwitch::Disabled;\n",
    ),
    "a-cpp-file-outside-a-runner": (
        "src/render.cpp",
        "project.set_impeller_switch(flutter::ImpellerSwitch::Disabled);\n",
    ),
    "android-true": (MANIFEST, OFF["android"][1].replace('"false"', '"true"')),
    "plist-true": (PLIST, OFF["plist"][1].replace("<false />", "<true />")),
    "linux-true": (LINUX, OFF["linux"][1].replace("FALSE", "TRUE")),
    "windows-enabled": (WINDOWS, OFF["windows"][1].replace("Disabled", "Enabled")),
    "android-comment": (
        MANIFEST,
        (
            '<manifest>\n<!-- <meta-data android:name="io.flutter.embedding.android.EnableImpeller"'
            ' android:value="false" /> -->\n</manifest>\n'
        ),
    ),
    "linux-comment": (
        LINUX,
        "// fl_dart_project_set_enable_impeller(project, FALSE);\nint x;\n",
    ),
}


def changed(root: Path, name: str, text: str) -> dict[str, list[tuple[int, str]]]:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    return {name: list(enumerate(text.splitlines(), 1))}


@pytest.mark.parametrize("case", OFF.values(), ids=OFF)
def test_a_changed_platform_file_that_turns_impeller_off_fails(
    tmp_path: Path, case: tuple[str, str, int]
) -> None:
    name, text, line = case
    with pytest.raises(ValueError) as error:
        ui_source_check(tmp_path, changed(tmp_path, name, text))
    assert f"{name}:{line}: turns the Impeller renderer off" in str(error.value)


@pytest.mark.parametrize("case", ON.values(), ids=ON)
def test_impeller_left_on_passes(tmp_path: Path, case: tuple[str, str]) -> None:
    ui_source_check(tmp_path, changed(tmp_path, *case))


def test_an_unchanged_platform_file_is_not_read(tmp_path: Path) -> None:
    name, text, _ = OFF["android"]
    changed(tmp_path, name, text)
    ui_source_check(tmp_path, changed(tmp_path, "lib/main.dart", "void main() {}\n"))
