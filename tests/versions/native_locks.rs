use super::ground::{Fine, Ground, READ, ground, said};
use super::ws::command;
use std::error::Error;

const RESOLVED: &str = "ios/Runner.xcworkspace/xcshareddata/swiftpm/Package.resolved";

fn lock(version: &str, hash: char) -> String {
    format!(
        "packages:\n  sentry:\n    dependency: \"direct main\"\n    description:\n      name: sentry\n      sha256: {}\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"{version}\"\nsdks:\n  dart: \">=3.5.0 <4.0.0\"\n",
        hash.to_string().repeat(64)
    )
}

/// Flutter apps in these folders, each with these files, and the commit of them.
fn apps(name: &str, folders: &[&str], files: &[&str]) -> Result<(Ground, String), Box<dyn Error>> {
    let ground = ground(&format!("native-{name}"))?;
    for folder in folders {
        ground.write(&format!("{folder}pubspec.yaml"), "name: app\n")?;
        ground.write(&format!("{folder}pubspec.lock"), &lock("10.7.0", 'a'))?;
        for file in files {
            ground.write(&format!("{folder}{file}"), "old\n")?;
        }
    }
    let base = ground.commit("base")?;
    Ok((ground, base))
}

fn moved(ground: &Ground, folder: &str) -> Fine {
    ground.write(&format!("{folder}pubspec.lock"), &lock("10.8.0", 'b'))
}

/// The lines about a lock file of a Mac, and the exit code.
fn told(ground: &Ground, words: &[&str]) -> Result<(Vec<String>, Option<i32>), Box<dyn Error>> {
    let mut program = command::program()?;
    let out = program
        .args(words)
        .env("XDG_DATA_HOME", &ground.xdg)
        .env("HARD_ENG_TEST_NOW", READ.to_string())
        .current_dir(&ground.root)
        .output()?;
    let all = said(&out);
    let lines = all.lines().map(str::trim_start);
    let lines = lines.filter(|line| line.contains(" did not change with "));
    Ok((lines.map(str::to_owned).collect(), out.status.code()))
}

fn version_only(ground: &Ground, base: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let (lines, code) = told(ground, &["version-only", "--base", base])?;
    assert_eq!(code, Some(0), "{lines:?}");
    Ok(lines)
}

#[test]
fn an_unchanged_lock_file_of_a_mac_is_named_and_the_exit_code_stays() -> Fine {
    let all = ["ios/Podfile.lock", "macos/Podfile.lock", RESOLVED];
    let (ground, base) = apps("named", &["app/"], &all)?;
    assert_eq!(
        told(&ground, &["version-only", "--base", &base])?,
        (vec![], Some(1))
    );
    moved(&ground, "app/")?;
    let wanted = [
        "app/ios/Podfile.lock did not change with app/pubspec.lock. If a moved package has code for iOS, run this on a Mac and commit the file: cd app && flutter pub get && flutter build ios --config-only --no-codesign && cd ios && pod install".to_owned(),
        format!("app/{RESOLVED} did not change with app/pubspec.lock. If a moved package has code for iOS, resolve the Swift packages of app/ios on a Mac and commit the file"),
        "app/macos/Podfile.lock did not change with app/pubspec.lock. If a moved package has code for macOS, run this on a Mac and commit the file: cd app && flutter pub get && flutter build macos --config-only && cd macos && pod install".to_owned(),
    ];
    assert_eq!(version_only(&ground, &base)?, wanted);
    let versions = ["versions", "--base", &base];
    // With no stored copy the answer stays not known, and the lines are told.
    assert_eq!(told(&ground, &versions)?, (wanted.to_vec(), Some(2)));

    // A change that does more than move versions gets the lines too, and stays a no.
    ground.write("app/lib/a.dart", "void main() {}\n")?;
    let more = told(&ground, &["version-only", "--base", &base])?;
    assert_eq!(more, (wanted.to_vec(), Some(1)));
    Ok(())
}

#[test]
fn a_lock_file_of_a_mac_that_changed_too_is_not_named() -> Fine {
    let (ground, base) = apps("both", &[""], &["ios/Podfile.lock", RESOLVED])?;
    moved(&ground, "")?;
    ground.write("ios/Podfile.lock", "new\n")?;
    let (lines, _) = told(&ground, &["version-only", "--base", &base])?;
    let wanted = format!(
        "{RESOLVED} did not change with pubspec.lock. If a moved package has code for iOS, resolve the Swift packages of ios on a Mac and commit the file"
    );
    assert_eq!(lines, [wanted]);
    ground.write(RESOLVED, "new\n")?;
    ground.commit("both")?;
    for words in ["version-only", "versions"] {
        assert_eq!(told(&ground, &[words, "--base", &base])?.0, [""; 0]);
    }
    Ok(())
}

#[test]
fn the_command_for_an_app_at_the_top_enters_no_folder() -> Fine {
    let (ground, base) = apps("top", &[""], &["ios/Podfile.lock", "ios/Pods/Podfile.lock"])?;
    // Another SDK alone moves no package.
    let sdk = lock("10.7.0", 'a').replace(">=3.5.0", ">=3.6.0");
    ground.write("pubspec.lock", &sdk)?;
    let (lines, _) = told(&ground, &["version-only", "--base", &base])?;
    assert_eq!(lines, [""; 0]);
    moved(&ground, "")?;
    let wanted = "ios/Podfile.lock did not change with pubspec.lock. If a moved package has code for iOS, run this on a Mac and commit the file: flutter pub get && flutter build ios --config-only --no-codesign && cd ios && pod install";
    for words in ["version-only", "versions"] {
        assert_eq!(told(&ground, &[words, "--base", &base])?.0, [wanted]);
    }
    Ok(())
}

#[test]
fn only_the_files_of_the_app_whose_lock_moved_are_named() -> Fine {
    let folders = ["apps/one/", "apps/two/", "apps/two/ios/tool/"];
    let (ground, base) = apps("two", &folders, &["ios/Podfile.lock"])?;
    moved(&ground, "apps/two/")?;
    let lines = version_only(&ground, &base)?;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let start = "apps/two/ios/Podfile.lock did not change with apps/two/pubspec.lock. ";
    assert!(
        lines.iter().all(|line| line.starts_with(start)),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn an_app_with_no_folder_of_a_mac_and_a_lock_that_stays_get_no_line() -> Fine {
    let (ground, base) = apps(
        "linux",
        &["app/"],
        &["linux/Podfile.lock", "Package.resolved"],
    )?;
    moved(&ground, "app/")?;
    assert_eq!(version_only(&ground, &base)?, [""; 0]);

    let (ground, base) = apps("stays", &["app/"], &["ios/Podfile.lock"])?;
    ground.write("app/note.txt", "one\n")?;
    let none = told(&ground, &["version-only", "--base", &base])?;
    assert_eq!(none, (vec![], Some(1)));
    // A file that Git ignores is no part of the project.
    ground.write(".gitignore", "Podfile.lock\n")?;
    ground.git(&["rm", "-q", "--cached", "app/ios/Podfile.lock"])?;
    let base = ground.commit("ignored")?;
    moved(&ground, "app/")?;
    assert_eq!(version_only(&ground, &base)?, [""; 0]);
    Ok(())
}

#[test]
fn an_app_of_a_workspace_follows_the_lock_above_it() -> Fine {
    let (ground, _) = apps("workspace", &[""], &[])?;
    ground.write(
        "apps/shop/pubspec.yaml",
        "name: shop\nresolution: workspace\n",
    )?;
    ground.write("apps/shop/ios/Podfile.lock", "old\n")?;
    ground.write("apps/alone/pubspec.yaml", "name: alone\n")?;
    ground.write("apps/alone/ios/Podfile.lock", "old\n")?;
    let base = ground.commit("workspace")?;
    moved(&ground, "")?;
    let lines = version_only(&ground, &base)?;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let start = "apps/shop/ios/Podfile.lock did not change with pubspec.lock. ";
    assert!(
        lines.iter().all(|line| line.starts_with(start)),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn versions_names_the_files_of_its_own_project_and_a_command_that_works_from_here() -> Fine {
    let folders = ["a b/app/", "other/"];
    let (ground, base) = apps("root", &folders, &["ios/Podfile.lock"])?;
    for folder in folders {
        moved(&ground, folder)?;
    }
    let words = ["versions", "--base", &base, "--root", "a b"];
    let (lines, _) = told(&ground, &words)?;
    assert_eq!(
        lines,
        [
            "app/ios/Podfile.lock did not change with app/pubspec.lock. If a moved package has code for iOS, run this on a Mac and commit the file: cd 'a b/app' && flutter pub get && flutter build ios --config-only --no-codesign && cd ios && pod install"
        ]
    );
    Ok(())
}
