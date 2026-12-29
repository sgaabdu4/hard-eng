use super::{file, said};
use hard_eng::version_only::judge;

const SETTINGS: &str = r#"{ "schema_version": 1, "flutter": "3.47.9", "deploy_units": [] }"#;
const FVM: &str = "{\"flutter\": \"3.47.9\"}\n";
const DEPLOY: &str =
    "jobs:\n  a:\n    steps:\n      - run: flutter build web # 3.47.9\n      - run: other 3.47.9\n";

/// What the command says for the settings and one file beside them, each with one text put in place of another.
fn told(settings: (&str, &str), beside: (&str, &str, (&str, &str))) -> Result<Vec<String>, String> {
    let (path, text, (from, to)) = beside;
    said(judge(&[
        file(
            "app/hard-eng.json",
            SETTINGS,
            &SETTINGS.replace(settings.0, settings.1),
        ),
        file(path, text, &text.replace(from, to)),
    ]))
}

#[test]
fn a_new_sdk_version_with_the_files_that_name_it_only_moves_a_version() {
    let up = ("3.47.9", "3.50.4");
    let moved = |file: &str| format!("{file}: flutter 3.47.9 -> 3.50.4");
    for (path, text, swap) in [
        ("app/.fvmrc", FVM, up),
        (".fvmrc", FVM, up),
        ("app/parts/.fvm/fvm_config.json", FVM, up),
        (
            ".fvm/fvm_config.json",
            "{\n  \"flutterSdkVersion\": \"3.47.9\",\n  \"flavors\": {}\n}\n",
            up,
        ),
        (
            "app/.tool-versions",
            "flutter 3.47.9-stable\nnode 3.47.9\n",
            ("flutter 3.47.9", "flutter 3.50.4"),
        ),
        (
            ".github/workflows/deploy.yml",
            DEPLOY,
            ("web # 3.47.9", "web # 3.50.4"),
        ),
        (
            ".github/workflows/image.yml",
            "steps:\n  - uses: a/flutter@0123 # 3.47.9\n  - uses: docker://a/flutter:3.47.9\n",
            ("flutter:3.47.9", "flutter:3.50.4"),
        ),
    ] {
        let wanted = vec![moved("app/hard-eng.json"), moved(path)];
        assert_eq!(told(up, (path, text, swap)), Ok(wanted), "{path}");
    }
}

/// A runtime takes the digest, so a new number beside the old digest would name a version that does not run.
#[test]
fn an_image_with_a_digest_is_no_move_of_a_version() {
    let up = ("3.47.9", "3.50.4");
    for image in [
        "a/flutter:3.47.9@sha256:0123",
        "\"a/flutter:3.47.9@sha256:0123\"",
        "a/flutter@sha256:0123 # 3.47.9",
    ] {
        let path = ".github/workflows/image.yml";
        let text = format!("jobs:\n  a:\n    container:\n      image: {image}\n");
        let said = told(up, (path, &text, up));
        let is_named = said.as_ref().is_err_and(|why| why.starts_with(path));
        assert!(is_named, "{image}: {said:?}");
    }
}

/// A workflow can name Dart and Flutter, and the SDKs of two projects.
#[test]
fn one_file_can_move_the_versions_of_more_than_one_sdk() {
    let settings = |flutter: &str, dart: &str| {
        format!(r#"{{ "schema_version": 1, "flutter": "{flutter}", "dart": "{dart}" }}"#)
    };
    let workflow = |one: &str, dart: &str, other: &str| {
        format!(
            "jobs:\n  a:\n    steps:\n      - run: flutter a # {one}\n      - run: dart b # {dart}\n      - run: flutter c # {other}\n"
        )
    };
    let path = ".github/workflows/deploy.yml";
    let judged = |new: String| {
        said(judge(&[
            file(
                "app/hard-eng.json",
                &settings("3.41.0", "3.10.0"),
                &settings("3.44.0", "3.12.0"),
            ),
            file(
                "web/hard-eng.json",
                &settings("3.44.0", "3.12.0"),
                &settings("3.47.9", "3.12.0"),
            ),
            file(path, &workflow("3.41.0", "3.10.0", "3.44.0"), &new),
        ]))
    };
    let told = judged(workflow("3.44.0", "3.12.0", "3.47.9")).unwrap_or_default();
    for line in [
        "flutter 3.44.0 -> 3.47.9",
        "flutter 3.41.0 -> 3.44.0",
        "dart 3.10.0 -> 3.12.0",
    ] {
        assert!(told.contains(&format!("{path}: {line}")), "{told:#?}");
    }
    assert!(judged(workflow("3.44.0", "3.12.1", "3.47.9")).is_err());
}

/// Two projects leave the same version for different ones, and one workflow names both.
#[test]
fn one_workflow_can_move_one_old_version_to_two_new_ones() {
    let path = ".github/workflows/deploy.yml";
    let workflow = |one: &str, other: &str| {
        format!(
            "jobs:\n  a:\n    steps:\n      - run: flutter a # {one}\n      - run: flutter b # {other}\n"
        )
    };
    let judged = |new: String| {
        said(judge(&[
            file(
                "app/hard-eng.json",
                SETTINGS,
                &SETTINGS.replace("3.47.9", "3.50.0"),
            ),
            file(
                "web/hard-eng.json",
                SETTINGS,
                &SETTINGS.replace("3.47.9", "3.50.4"),
            ),
            file(path, &workflow("3.47.9", "3.47.9"), &new),
        ]))
    };
    let told = judged(workflow("3.50.0", "3.50.4")).unwrap_or_default();
    for to in ["3.50.0", "3.50.4"] {
        assert!(
            told.contains(&format!("{path}: flutter 3.47.9 -> {to}")),
            "{told:#?}"
        );
    }
    assert!(judged(workflow("3.50.0", "3.50.1")).is_err());
}

/// The official action of Dart names its SDK by the action alone, and a package can name an exact Flutter.
#[test]
fn each_exact_place_that_names_the_sdk_moves_with_the_settings() {
    let up = ("3.47.9", "3.50.4");
    let path = ".github/workflows/deploy.yml";
    let step = |action: &str| {
        format!(
            "jobs:\n  a:\n    steps:\n      - uses: {action}@0123\n        with:\n          sdk: 3.47.9\n      - run: x\n"
        )
    };
    assert!(
        told(
            up,
            (
                path,
                &step("a/setup-flutter"),
                ("sdk: 3.47.9", "sdk: 3.50.4")
            )
        )
        .is_ok()
    );
    assert!(told(up, (path, &step("a/other"), ("sdk: 3.47.9", "sdk: 3.50.4"))).is_err());
    let spec = |place: &str| format!("name: a\nenvironment:\n  sdk: ^3.9.0\n{place}\n");
    let pubspec = "app/pubspec.yaml";
    assert!(told(up, (pubspec, &spec("  flutter: 3.47.9"), up)).is_ok());
    assert!(told(up, (pubspec, &spec("  flutter: \">=3.47.9\""), up)).is_err());
    assert!(told(up, (pubspec, &spec("other:\n  flutter: 3.47.9"), up)).is_err());
    assert!(
        told(
            up,
            (
                path,
                "jobs:\n  # Since flutter 3.47.9 this is slow.\n  a: 1\n",
                up
            )
        )
        .is_err()
    );
}

#[test]
fn the_number_of_an_action_is_no_version_of_an_sdk() {
    let up = ("3.47.9", "3.50.4");
    let path = ".github/workflows/deploy.yml";
    let step = |step: &str| format!("jobs:\n  a:\n    steps:\n      - {step}\n");
    for text in [
        "{ uses: x/flutter@3.47.9 }",
        "'uses': x/flutter@3.47.9",
        "uses: x/flutter@0123 # 3.47.9",
    ] {
        assert!(told(up, (path, &step(text), up)).is_err(), "{text}");
    }
    let text = step("{ uses: x/flutter@3.47.9, with: { version: 3.47.9 } }");
    let input = ("version: 3.47.9", "version: 3.50.4");
    assert!(told(up, (path, &text, input)).is_ok());
    // The nearest word before the number says what it is.
    for (text, is_sdk) in [
        ("run: flutter pub global activate melos 3.47.9", false),
        ("run: flutter build && npx tool@3.47.9", false),
        ("run: flutter pub add flutter_bloc:3.47.9", false),
        ("run: pip install flutter_gen==3.47.9", false),
        ("run: pip install 'flutter_gen>=3.47.9'", false),
        ("run: pip install flutter-gen~=3.47.9", false),
        ("run: FLUTTER_VERSION==3.47.9", true),
        ("env: { FLUTTER: 1, NODE_VERSION: 3.47.9 }", false),
        (
            "run: curl -O https://a.invalid/stable/macos/flutter_macos_arm64_3.47.9-stable.zip",
            true,
        ),
        (
            "run: git clone --depth 1 -b 3.47.9 https://a.invalid/flutter.git",
            true,
        ),
        ("run: cd flutter && git checkout 3.47.9", true),
        ("key: flutter-${{ runner.os }}-3.47.9", true),
        ("flutter-version: ${{ inputs.version || '3.47.9' }}", true),
        ("run: asdf install flutter 3.47.9", true),
        (
            "run: git clone https://a.invalid/flutter.git -b 3.47.9",
            true,
        ),
        ("run: FLUTTER_VERSION=3.47.9 ./get.sh", true),
        ("run: get flutter_linux_3.47.9-stable.tar.xz", true),
        ("run: flutter --version | grep \"3.47.9\"", true),
    ] {
        assert_eq!(told(up, (path, &step(text), up)).is_ok(), is_sdk, "{text}");
    }
}

/// `pub get` of a new SDK raises the lowest SDK and the packages that the SDK names.
#[test]
fn the_lock_of_dart_moves_with_the_sdk() {
    let lock = |meta: (&str, char), dart: &str| {
        let (version, hash) = (meta.0, meta.1.to_string().repeat(64));
        format!(
            "packages:\n  meta:\n    dependency: transitive\n    description:\n      name: meta\n      sha256: \"{hash}\"\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"{version}\"\nsdks:\n  dart: \"{dart}\"\n  flutter: \">=3.35.0\"\n"
        )
    };
    let path = "app/part/pubspec.lock";
    let old = lock(("1.16.0", 'a'), ">=3.9.0-0 <4.0.0");
    let new = lock(("1.17.0", 'b'), ">=3.10.0 <4.0.0");
    let up = SETTINGS.replace("3.47.9", "3.50.4");
    let judged = |settings: &str, new: &str| {
        said(judge(&[
            file("app/hard-eng.json", SETTINGS, settings),
            file(path, &old, new),
        ]))
    };
    let wanted = vec![
        "app/hard-eng.json: flutter 3.47.9 -> 3.50.4".to_owned(),
        format!("{path}: meta 1.16.0 -> 1.17.0"),
        format!("{path}: dart (sdks) >=3.9.0-0 <4.0.0 -> >=3.10.0 <4.0.0"),
    ];
    assert_eq!(judged(&up, &new), Ok(wanted));
    let more = format!(
        "  more:\n    dependency: transitive\n    description:\n      name: more\n      sha256: \"{}\"\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"1.0.0\"\nsdks:",
        "c".repeat(64)
    );
    let brought = lock(("1.16.0", 'a'), ">=3.10.0 <4.0.0").replace("sdks:", &more);
    let wanted = vec![
        "app/hard-eng.json: flutter 3.47.9 -> 3.50.4".to_owned(),
        format!("{path}: more 1.0.0 is new"),
        format!("{path}: dart (sdks) >=3.9.0-0 <4.0.0 -> >=3.10.0 <4.0.0"),
    ];
    assert_eq!(judged(&up, &brought), Ok(wanted));
    let table = format!("{path} sdks changes, and it is no table of versions");
    assert_eq!(judged(SETTINGS, &new), Err(table));
    for dart in [">=3.8.0 <4.0.0", ">=3.10.0 <5.0.0", "any"] {
        assert!(judged(&up, &lock(("1.17.0", 'b'), dart)).is_err(), "{dart}");
    }
}

#[test]
fn another_change_beside_a_new_sdk_version_makes_a_no() {
    let up = ("3.47.9", "3.50.4");
    let settings = "app/hard-eng.json";
    let workflow = ".github/workflows/deploy.yml";
    let follower = "changes more than the version of an SDK that hard-eng.json moves too";
    let action = "changes more than the version of an action";
    for (settings_swap, beside, wanted) in [
        (
            ("3.47.9", "3.41.0"),
            ("app/.fvmrc", FVM, up),
            format!("{settings} flutter does not move to a higher version, 3.47.9 to 3.41.0"),
        ),
        (
            ("\"3.47.9\"", "\"stable\""),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes flutter in more than its exact version"),
        ),
        (
            ("\"flutter\": \"3.47.9\", ", ""),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes flutter in more than its exact version"),
        ),
        (
            ("9\", \"deploy_units\": []", "10\", \"deploy_units\": [1]"),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes more than the version of the SDK"),
        ),
        (
            ("3.47.9", "3.47.9"),
            ("app/.fvmrc", FVM, up),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("app/.fvmrc", FVM, ("3.47.9", "3.50.3")),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("app/.fvmrc", FVM, ("3.47.9\"", "3.50.4\", \"more\": 1")),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("web/.fvmrc", FVM, up),
            format!("web/.fvmrc {follower}"),
        ),
        (up, (workflow, DEPLOY, up), format!("{workflow} {action}")),
        (
            up,
            (workflow, DEPLOY, ("web # 3.47.9", "ios # 3.50.4")),
            format!("{workflow} {action}"),
        ),
    ] {
        assert_eq!(told(settings_swap, beside), Err(wanted));
    }
}
