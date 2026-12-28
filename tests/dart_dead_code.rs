//! The job `dart-dead-code` through the real `check`, with the pinned Dart Decimate.

mod command;
mod dart_project;
mod dart_sdk;
mod scratch;
mod support;

use dart_project::{Files, Project};
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const JOB: &str = "dart-dead-code";
const PUBSPEC: (&str, &str) = ("pubspec.yaml", "name: own\n");
const MAIN: (&str, &str) = (
    "lib/main.dart",
    "import 'a.dart';\n\nvoid main() {\n  print(first());\n}\n",
);
const CHAIN: Files = &[
    PUBSPEC,
    MAIN,
    (
        "lib/a.dart",
        "import 'b.dart';\n\nint first() => second();\n",
    ),
    (
        "lib/b.dart",
        "import 'c.dart';\n\nint second() => third();\n",
    ),
    ("lib/c.dart", "int third() => 3;\n"),
];
const ALONE: (&str, &str) = ("lib/a.dart", "int first() => 1;\n");

/// A function of `steps` branches.
fn long(name: &str, steps: usize) -> String {
    let lines: String = (0..steps)
        .map(|n| format!("  if (n > {n}) {{\n    total += {n} * n;\n  }}\n"))
        .collect();
    format!("int {name}(int n) {{\n  var total = 0;\n{lines}  return total;\n}}\n")
}

fn project(name: &str, files: Files) -> Result<Project, Box<dyn Error>> {
    let version = hard_eng::dart_decimate::VERSION;
    let real = format!("dart-decimate/{version}/dart-decimate");
    let real = command::bun_dir()?.with_file_name(real);
    let project = Project::new(name, files)?;
    project.tool("dart-decimate", &real)?;
    Ok(project)
}

/// Each start of a line must be there, and no other line of the job.
fn names(project: &Project, wanted: &[&str]) -> Fine {
    let all = project.check()?;
    assert!(started(&all), "the job did not start: {all}");
    assert_lines(&all, wanted);
    Ok(())
}

fn assert_lines(all: &str, wanted: &[&str]) {
    let end = format!("({JOB})");
    let lines: Vec<&str> = all.lines().filter(|line| line.ends_with(&end)).collect();
    for start in wanted {
        assert!(
            lines.iter().any(|line| line.starts_with(start)),
            "no {start} in {all}"
        );
    }
    assert_eq!(lines.len(), wanted.len(), "{all}");
    let bad = format!("{JOB}: ");
    let is_bad = |line: &str| line.starts_with(&bad) && !line.contains(" old finding");
    assert!(!all.lines().any(is_bad), "{all}");
}

fn started(all: &str) -> bool {
    all.contains(&format!("memory booking: starts, {JOB} project"))
}

#[test]
fn each_file_that_loses_its_last_use_is_named_though_it_did_not_change() -> Fine {
    let project = project("dart-dead-chain", CHAIN)?;
    project.edit(&[ALONE])?;
    names(
        &project,
        &[
            "lib/b.dart:1 dart-decimate/dead-file",
            "lib/c.dart:1 dart-decimate/dead-file",
        ],
    )
}

#[test]
fn a_file_with_a_use_passes_and_a_test_alone_counts_as_a_use() -> Fine {
    let project = project("dart-dead-used", CHAIN)?;
    project.edit(&[
        ("lib/d.dart", "int fourth() => 4;\n"),
        (
            "test/d_test.dart",
            "import 'package:own/d.dart';\n\nvoid main() {\n  assert(fourth() == 4);\n}\n",
        ),
    ])?;
    names(&project, &[])
}

#[test]
fn settings_of_the_project_cannot_take_a_finding_away() -> Fine {
    let project = project("dart-dead-settings", CHAIN)?;
    project.edit(&[
        ALONE,
        (
            "dart-decimate.json",
            r#"{"ignore":["lib/**"],"health":{"max_crap":30}}"#,
        ),
    ])?;
    names(&project, &["lib/b.dart:1 ", "lib/c.dart:1 "])
}

#[test]
fn an_old_finding_does_not_block_and_is_counted() -> Fine {
    let mut project = project("dart-dead-old", CHAIN)?;
    project.edit(&[("lib/old.dart", "int old() => 0;\n")])?;
    project.commit()?;
    project.edit(&[("lib/c.dart", "int third() => 4;\n")])?;
    let all = project.check()?;
    assert_lines(&all, &[]);
    assert!(all.contains("dart-dead-code: 1 old finding"), "{all}");
    Ok(())
}

#[test]
fn a_text_that_hides_a_finding_is_a_finding() -> Fine {
    let project = project("dart-dead-hiding", CHAIN)?;
    project.edit(&[(
        "lib/spare.dart",
        "// dart-decimate-ignore-file dead-file\nint spare() => 0;\n",
    )])?;
    let all = project.check()?;
    assert!(
        all.contains("lib/spare.dart:1 dart-decimate-ignore"),
        "{all}"
    );
    Ok(())
}

#[test]
fn an_app_with_a_program_for_each_flavor_is_an_app_too() -> Fine {
    let main = |name| (name, MAIN.1);
    let base = [
        PUBSPEC,
        main("lib/main_dev.dart"),
        main("lib/main_live.dart"),
        ALONE,
    ];
    let project = project("dart-dead-flavor", &base)?;
    project.edit(&[("lib/b.dart", "int second() => 2;\n")])?;
    names(&project, &["lib/b.dart:1 dart-decimate/dead-file"])
}

#[test]
fn a_public_file_of_a_package_that_another_one_needs_is_used() -> Fine {
    let project = project(
        "dart-dead-library",
        &[
            (
                "app/pubspec.yaml",
                "name: app\ndependencies:\n  kit:\n    path: ../kit\n",
            ),
            ("app/lib/main.dart", "void main() {}\n"),
            ("kit/pubspec.yaml", "name: kit\n"),
            ("kit/lib/kit.dart", "int kit() => 1;\n"),
        ],
    )?;
    project.edit(&[
        ("kit/lib/more.dart", "int more() => 2;\n"),
        ("kit/lib/src/inner.dart", "int inner() => 3;\n"),
    ])?;
    names(
        &project,
        &["kit/lib/src/inner.dart:1 dart-decimate/dead-file"],
    )
}

#[test]
fn a_new_copy_is_named_at_both_places_and_a_complex_function_once() -> Fine {
    let project = project("dart-dead-copy", &[PUBSPEC])?;
    let copy = |name| long(name, 9);
    project.edit(&[
        (
            "bin/one.dart",
            &(copy("one") + "void main() => print(one(1));\n"),
        ),
        (
            "bin/two.dart",
            &(copy("one") + "void main() => print(one(2));\n"),
        ),
        (
            "bin/big.dart",
            &(long("big", 30)
                .replace("total", "sum")
                .replace(" * n", " - 7 + n")
                + "void main() => print(big(2));\n"),
        ),
    ])?;
    let all = project.check()?;
    for wanted in [
        "bin/one.dart:5 dart-decimate/code-duplication",
        "bin/two.dart:5 dart-decimate/code-duplication",
        "bin/big.dart:1 dart-decimate/high-",
    ] {
        assert!(all.contains(wanted), "no {wanted} in {all}");
    }
    Ok(())
}

#[test]
fn a_file_that_the_tool_does_not_read_is_named() -> Fine {
    let project = project("dart-dead-unread", CHAIN)?;
    project.edit(&[("lib/build/plan.dart", "int plan() => 0;\n")])?;
    names(&project, &["lib/build/plan.dart:1 dart-decimate/not-read"])
}

#[test]
fn a_file_that_a_tool_wrote_is_no_copy() -> Fine {
    let project = project("dart-dead-generated", &[PUBSPEC])?;
    let text = |name| long(name, 9) + "void main() => print(one(1));\n";
    project.edit(&[
        ("bin/one.g.dart", &text("one")),
        ("bin/two.g.dart", &text("one")),
    ])?;
    names(&project, &[])
}

#[test]
fn the_same_state_starts_no_tool_again_and_a_changed_one_does() -> Fine {
    let project = project("dart-dead-again", CHAIN)?;
    project.edit(&[ALONE])?;
    assert!(started(&project.check()?));
    let again = project.check()?;
    assert!(!started(&again), "{again}");
    assert_lines(&again, &["lib/b.dart:1 ", "lib/c.dart:1 "]);
    project.edit(&[CHAIN[2]])?;
    project.edit(&[("lib/c.dart", "int third() => 5;\n")])?;
    names(&project, &[])
}

#[test]
fn a_missing_tool_is_owed_with_the_command() -> Fine {
    let project = project("dart-dead-missing", CHAIN)?;
    project.edit(&[ALONE])?;
    fs::remove_file(
        project
            .root
            .with_file_name("scanners")
            .join("dart-decimate"),
    )?;
    let all = project.check()?;
    assert!(
        all.contains("hard-eng tools install dart-decimate"),
        "{all}"
    );
    Ok(())
}

#[test]
fn a_new_package_that_no_dart_file_imports_is_no_finding() -> Fine {
    let project = project("dart-dead-packages", CHAIN)?;
    project.edit(&[(
        "pubspec.yaml",
        "name: own\ndependencies:\n  url_launcher_web: any\ndev_dependencies:\n  build_runner: any\n",
    )])?;
    names(&project, &[])
}

#[test]
fn what_an_ignored_generated_file_uses_is_used() -> Fine {
    let app = [
        ("pubspec.yaml", "name: own\npublish_to: none\n"),
        MAIN,
        (
            "lib/a.dart",
            "import 'r.gr.dart';\n\nint first() => page();\n",
        ),
        (".gitignore", ".dart_tool/\n*.gr.dart\n"),
    ];
    let project = project("dart-dead-ignored", &app)?;
    project.edit(&[
        (
            "lib/r.gr.dart",
            "import 'package:own/c.dart';\nimport 'pages/b.dart';\n\nint page() => Next().open() + third();\n",
        ),
        ("lib/c.dart", "int third() => 3;\n"),
        (
            "lib/pages/b.dart",
            "class Next {\n  int open() => 1;\n  int spare() => 2;\n}\n",
        ),
        ("lib/lost.dart", "int lost() => 3;\n"),
    ])?;
    names(
        &project,
        &[
            "lib/lost.dart:1 dart-decimate/dead-file",
            "lib/pages/b.dart:3 dart-decimate/unused-class-member",
        ],
    )
}

#[test]
fn a_link_to_a_dart_file_is_judged_at_its_target_alone() -> Fine {
    let mut project = project("dart-dead-link", CHAIN)?;
    symlink("deep.dart", project.root.join("lib/link.dart"))?;
    symlink("nowhere.dart", project.root.join("lib/broken.dart"))?;
    project.edit(&[("lib/deep.dart", &long("deep", 9))])?;
    project.commit()?;
    project.edit(&[("lib/c.dart", "int third() => 4;\n")])?;
    names(&project, &[])?;
    project.edit(&[("lib/lost.dart", "int lost() => 0;\n")])?;
    names(&project, &["lib/lost.dart:1 dart-decimate/dead-file"])
}

#[test]
fn a_broken_manifest_of_another_package_stops_nothing() -> Fine {
    let mut project = project("dart-dead-broken", CHAIN)?;
    project.edit(&[
        ("old [1]/pubspec.yaml", "name: [\n"),
        ("old [1]/lib/x.dart", "int x = 1;\n"),
        ("test/fixtures/bad/pubspec.yaml", "name: [\n"),
    ])?;
    project.commit()?;
    project.edit(&[ALONE])?;
    names(&project, &["lib/b.dart:1 ", "lib/c.dart:1 "])
}

#[test]
fn an_unused_public_name_in_a_package_below_is_named() -> Fine {
    let user = "name: own\ndependencies:\n  work:\n    path: jobs/work\n";
    let mut project = project("dart-dead-below", CHAIN)?;
    let used = "int used() => 1;\n";
    project.edit(&[
        ("pubspec.yaml", user),
        ("jobs/work/pubspec.yaml", "name: work\npublish_to: none\n"),
        (
            "jobs/work/lib/main.dart",
            "import 'src/env.dart';\nvoid main() => print(used());\n",
        ),
        ("jobs/work/lib/src/env.dart", used),
    ])?;
    project.commit()?;
    let more = format!("{used}int spare() => 5;\n");
    project.edit(&[("jobs/work/lib/src/env.dart", &more)])?;
    names(&project, &["jobs/work/lib/src/env.dart:2 "])?;
    let user = "import 'package:work/src/env.dart';\nvoid main() => print(spare());\n";
    project.edit(&[("test/spare_test.dart", user)])?;
    let all = project.check()?;
    assert!(!all.contains("env.dart:2 "), "{all}");
    Ok(())
}

#[test]
fn a_package_with_no_entry_and_an_export_for_two_platforms_stop_nothing() -> Fine {
    let mut project = project("dart-dead-kit", CHAIN)?;
    let export = "export 'src/stub.dart' if (dart.library.io) 'src/io.dart';\n";
    project.edit(&[
        ("kit/pubspec.yaml", "name: kit\n"),
        ("kit/lib/src/part.dart", "int part() => 1;\n"),
        ("two/pubspec.yaml", "name: two\n"),
        ("two/lib/src/stub.dart", "int two() => 1;\n"),
        ("two/lib/src/io.dart", "int two() => 2;\n"),
        ("two/lib/two.dart", "int one() => 1;\n"),
        ("lib/src/stub.dart", "int two() => 1;\n"),
        ("lib/src/io.dart", "int two() => 2;\n"),
    ])?;
    project.commit()?;
    project.edit(&[("two/lib/two.dart", export), ("lib/two.dart", export)])?;
    let all = project.check()?;
    assert!(!all.contains("cannot be trusted"), "{all}");
    assert!(!all.contains("duplicate-export"), "{all}");
    project.commit()?;
    project.edit(&[ALONE])?;
    names(&project, &["lib/b.dart:1 ", "lib/c.dart:1 "])
}

#[test]
fn an_installed_skill_with_dart_files_is_not_judged() -> Fine {
    let mut project = project("dart-dead-skill", CHAIN)?;
    let copied =
        "int long(int a) {\n  final b = a + 1;\n  final c = b * 2;\n  print(c);\n  return c;\n}\n"
            .repeat(9);
    project.edit(&[
        (".agents/skills/app/templates/lib/more.dart", &copied),
        (".agents/skills/app/templates/lib/again.dart", &copied),
        (".agents/skills/app/build/made.dart", "int a = 1;\n"),
        ("jobs/work/pubspec.yaml", "name: work\n"),
        ("jobs/work/.claude/skills/own/lib/more.dart", &copied),
        ("jobs/work/lib/work.dart", "int work() => 1;\n"),
    ])?;
    let all = project.check()?;
    assert!(!all.contains("cannot be trusted"), "{all}");
    assert!(!all.contains("dart-decimate/"), "{all}");
    project.commit()?;
    project.edit(&[ALONE])?;
    names(&project, &["lib/b.dart:1 ", "lib/c.dart:1 "])
}

#[test]
fn a_setting_of_the_build_is_no_finding() -> Fine {
    let project = project("dart-dead-setting", CHAIN)?;
    let setting = "import 'a.dart';\n\nconst isTrial = bool.fromEnvironment('TRIAL');\n\nvoid main() => print(isTrial ? 0 : first());\n";
    project.edit(&[("lib/main.dart", setting)])?;
    let all = project.check()?;
    assert!(!all.contains("dart-decimate/"), "{all}");
    Ok(())
}

#[test]
fn a_function_that_the_system_starts_is_used() -> Fine {
    let project = project("dart-dead-pragma", CHAIN)?;
    let more = "import 'src/wake.dart';\n\nint more() => used();\n";
    let wake = "int used() => 1;\n\n/// The system calls it.\n@pragma('vm:entry-point')\n@deprecated\nvoid wake() {}\n";
    let user = "import 'package:own/src/more.dart';\n\nvoid main() => more();\n";
    project.edit(&[
        ("lib/src/more.dart", more),
        ("lib/src/src/wake.dart", wake),
        ("test/more_test.dart", user),
    ])?;
    let all = project.check()?;
    assert!(!all.contains("dart-decimate/"), "{all}");
    let spare = format!("{wake}\nvoid spare() {{}}\n");
    project.edit(&[("lib/src/src/wake.dart", &spare)])?;
    names(&project, &["lib/src/src/wake.dart:8 "])
}

#[test]
fn a_package_beside_the_project_is_read_and_not_judged() -> Fine {
    let user = "name: own\ndependencies:\n  dep:\n    path: ../dep\n";
    let mut project = project("dart-dead-beside", CHAIN)?;
    let dep = project.root.with_file_name("dep");
    write(&dep, "pubspec.yaml", "name: dep\n")?;
    write(&dep, "lib/dep.dart", "int dep() => 1;\n")?;
    write(&dep, "lib/src/unused.dart", "int unused() => 1;\n")?;
    project.edit(&[("pubspec.yaml", user)])?;
    project.commit()?;
    let all = project.check()?;
    assert!(!all.contains("cannot be trusted"), "{all}");
    project.edit(&[ALONE])?;
    names(&project, &["lib/b.dart:1 ", "lib/c.dart:1 "])
}

#[test]
fn an_import_against_the_layers_of_the_project_is_named_and_an_old_one_is_not() -> Fine {
    let core = "import '../features/f.dart';\n\nint one() => feature();\n";
    let mut project = project(
        "dart-dead-layers",
        &[
            ("app/pubspec.yaml", "name: own\n"),
            (
                "app/lib/main.dart",
                "import 'core/new.dart';\nimport 'core/old.dart';\n\nvoid main() {\n  print(one() + two());\n}\n",
            ),
            ("app/lib/core/old.dart", core),
            ("app/lib/core/new.dart", "int two() => 2;\n"),
            ("app/lib/features/f.dart", "int feature() => 3;\n"),
        ],
    )?;
    project.edit(&[(
        "app/.dart-decimaterc",
        "// The layers.\n{\"boundaries\": [\"lib/core:lib/features\"]}\n",
    )])?;
    let all = project.check()?;
    assert_lines(&all.replace("dart-dead-code: this change also", ""), &[]);
    assert!(
        all.contains("changes the layers of the project, so read that part: app/.dart-decimaterc"),
        "{all}"
    );
    project.commit()?;
    let two = core.replace("one", "two");
    project.edit(&[("app/lib/core/new.dart", &two)])?;
    names(
        &project,
        &["app/lib/core/new.dart:1 dart-decimate/boundary-violation"],
    )?;
    project.edit(&[(
        "app/.dart-decimaterc",
        "boundaries = [{ from = \"lib/core\", disallow = \"lib/other\" }]\n",
    )])?;
    let all = project.check()?;
    assert!(
        all.contains("1 old finding") || !all.contains("boundary-violation"),
        "{all}"
    );
    project.edit(&[("app/.dart-decimaterc", "{\"boundaries\": [{\"from\": 1}]}")])?;
    let all = project.check()?;
    assert!(
        all.contains("the layers of this file cannot be read, so no import is judged by them: app/.dart-decimaterc"),
        "{all}"
    );
    Ok(())
}

#[test]
fn a_new_file_in_no_layer_is_named_only_where_the_settings_ask_for_it() -> Fine {
    let project = project(
        "dart-dead-no-layer",
        &[
            PUBSPEC,
            MAIN,
            ALONE,
            (
                "dart-decimate.toml",
                "[boundaries]\nrules = [\"lib/core:lib/features\"]\n[boundaries.coverage]\nrequireAllFiles = true\nallowUnmatched = [\"lib/main.dart\"]\n",
            ),
        ],
    )?;
    project.edit(&[
        (
            "lib/a.dart",
            "import 'b.dart';\n\nint first() => second();\n",
        ),
        ("lib/b.dart", "int second() => 2;\n"),
    ])?;
    names(&project, &["lib/b.dart:1 dart-decimate/boundary-violation"])
}

#[test]
fn the_widgets_of_a_design_system_wait_for_their_first_page_with_what_they_import() -> Fine {
    let base = [PUBSPEC, ("lib/main.dart", "void main() {}\n")];
    let project = project("dart-dead-waiting", &base)?;
    let part = "import '../../words.dart';\n\nclass AppTitle extends StatelessWidget {\n  @override\n  Widget build(BuildContext context) => Text(shown());\n}\n";
    project.edit(&[
        ("lib/ui/atoms/app_title.dart", part),
        ("lib/words.dart", "String shown() => 'a';\n"),
    ])?;
    names(&project, &[])?;
    project.edit(&[("lib/lonely.dart", "int lonely() => 1;\n")])?;
    names(&project, &["lib/lonely.dart:1 dart-decimate/dead-file"])
}
