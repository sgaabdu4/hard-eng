mod command;
mod scratch;
mod support;

use serde_json::{Value, json};
use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

type Tested = Result<(), Box<dyn Error>>;

const GOOD: &str = "## Summary\n\n- The total now counts each line.\n\nUndo: revert the merge.\n\nNot checked: nothing on a phone.\n";

fn git(dir: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    Ok(())
}

/// A project on the branch `task`, one commit ahead of `main`, which is the default branch of `origin`.
fn project(name: &str, message: &str, files: &[(&str, &str)]) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", "main"])?;
    support::write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base (#1)"])?;
    git(
        &root,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/own/repo.git",
        ],
    )?;
    for branch in ["main", "develop"] {
        let name = format!("refs/remotes/origin/{branch}");
        git(&root, &["update-ref", &name, "HEAD"])?;
    }
    git(
        &root,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    )?;
    git(&root, &["checkout", "-q", "-b", "task"])?;
    support::write(&root, "src/total.txt", "1\n")?;
    for (path, text) in files {
        support::write(&root, path, text)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", message])?;
    Ok(root)
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

fn request(root: &Path, args: &[&str]) -> Result<Ran, Box<dyn Error>> {
    let out = command::program()?
        .arg("request")
        .args(args)
        .arg("--root")
        .arg(root)
        .current_dir(root)
        .output()?;
    Ok(Ran {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    })
}

fn check(root: &Path, base: &str, body: &str) -> Result<Ran, Box<dyn Error>> {
    support::write(root, "body.md", body)?;
    request(root, &["check", "--base", base, "--file", "body.md"])
}

fn passes(root: &Path, base: &str, body: &str) -> Tested {
    let ran = check(root, base, body)?;
    assert_eq!(ran.code, Some(0), "{body}\n{}{}", ran.out, ran.err);
    Ok(())
}

fn refuses(root: &Path, base: &str, body: &str, parts: &[&str]) -> Tested {
    let ran = check(root, base, body)?;
    assert_eq!(ran.code, Some(1), "{body}\n{}{}", ran.out, ran.err);
    for part in parts {
        assert!(ran.err.contains(part), "{part:?} in\n{}", ran.err);
    }
    Ok(())
}

const CRITERIA: &str = r#"{"schema_version": 1, "outcome": "The total counts each line.", "scope": "the total", "undo": "Revert the merge commit.", "criteria": [{"id": "a", "text": "the total", "proof": {"kind": "test", "file": "src/total.txt", "test": "total"}}]}"#;

/// The files behind `--attach`, each with the words that stand beside its picture.
fn attached(told: &str) -> Vec<(String, String)> {
    let options = told.split("--attach ").skip(1);
    let parts = options.filter_map(|one| one.trim().trim_matches('\'').split_once('#'));
    parts
        .map(|(file, words)| (file.to_owned(), words.to_owned()))
        .collect()
}

#[test]
fn write_shows_each_picture_of_a_test_before_and_after_and_no_other_picture() -> Tested {
    let new = [
        ("test/goldens/late.png", "late screen"),
        ("test/goldens/orders.png", "orders now"),
        ("web/icon.png", "icon"),
    ];
    let root = project("request-pictures", "Late orders", &new)?;
    git(&root, &["checkout", "-q", "main"])?;
    support::write(&root, "test/goldens/orders.png", "orders then")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "the first picture"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    git(&root, &["checkout", "task", "--", "."])?;
    git(&root, &["commit", "-q", "-m", "Late orders"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let list = "marks what changed:\n\n1. test/goldens/late.png (new, so one picture)\n2. test/goldens/orders.png\n";
    assert!(ran.out.ends_with(list), "{}", ran.out);
    let mut seen = Vec::new();
    for (file, words) in attached(&ran.err) {
        assert!(!ran.out.contains(&file), "{}", ran.out);
        seen.push((words, std::fs::read_to_string(file)?));
    }
    let wanted = [
        ("test/goldens/late.png after", "late screen"),
        ("test/goldens/orders.png before", "orders then"),
        ("test/goldens/orders.png after", "orders now"),
    ];
    assert_eq!(
        seen,
        wanted.map(|(words, text)| (words.into(), text.into()))
    );

    for name in ["a", "b", "c"] {
        support::write(&root, &format!("test/goldens/{name}.png"), name)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "More"])?;
    let ran = request(&root, &["write", "--base", "main"])?;
    let more =
        "\n4. test/goldens/late.png (new, so one picture)\n\nMore screens that look different: 1\n";
    assert!(ran.out.ends_with(more), "{}", ran.out);
    assert_eq!(attached(&ran.err).len(), 4, "{}", ran.err);

    git(&root, &["checkout", "-q", "main"])?;
    git(&root, &["checkout", "-q", "-b", "same"])?;
    support::write(&root, "web/icon.png", "another icon")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "Icon"])?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert!(
        !ran.out.contains("Screens") && !ran.err.contains("--attach"),
        "{}",
        ran.err
    );
    Ok(())
}

/// A PNG of `width` by `height` points, white but for a black block at `[left, top, right, bottom]`.
fn picture(width: u32, height: u32, block: [u32; 4]) -> Result<Vec<u8>, Box<dyn Error>> {
    picture_of(width, height, &[block])
}

/// The same with each of several blocks.
fn picture_of(width: u32, height: u32, blocks: &[[u32; 4]]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut points = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let is_block = blocks.iter().any(|[left, top, right, bottom]| {
                (*left..*right).contains(&x) && (*top..*bottom).contains(&y)
            });
            points.extend(if is_block { [0, 0, 0, 255] } else { [255; 4] });
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&points)?;
    writer.finish()?;
    Ok(file)
}

/// The colour of the point at `x`, `y` of a PNG file.
fn colour(file: &str, x: usize, y: usize) -> Result<[u8; 4], Box<dyn Error>> {
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file)?)).read_info()?;
    let mut points = vec![0; reader.output_buffer_size().ok_or("no size")?];
    let frame = reader.next_frame(&mut points)?;
    let at = (y * usize::try_from(frame.width)? + x) * 4;
    Ok(points.get(at..at + 4).ok_or("outside")?.try_into()?)
}

#[test]
fn write_marks_what_changed_with_a_red_box_and_only_counts_a_small_change() -> Tested {
    let root = project("request-marks", "Home", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let none = [0; 4];
    support::write(&root, "test/widget/card_test.dart", "void main() {}\n")?;
    for name in ["goldens/home", "goldens/tiny", "widget/card"] {
        let file = root.join(format!("test/{name}.png"));
        std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        std::fs::write(file, picture(800, 600, none)?)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "the first pictures"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    let block = [300, 200, 420, 280];
    std::fs::write(
        root.join("test/goldens/home.png"),
        picture(800, 600, block)?,
    )?;
    std::fs::write(
        root.join("test/widget/card.png"),
        picture(800, 600, [0, 0, 400, 300])?,
    )?;
    std::fs::write(
        root.join("test/goldens/tiny.png"),
        picture(800, 600, [5, 5, 7, 7])?,
    )?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "A block on the home screen"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let list = "A red box marks what changed:\n\n1. test/widget/card.png\n2. test/goldens/home.png\n\nScreens with only a small change, not shown: 1\n";
    assert!(ran.out.ends_with(list), "{}", ran.out);
    let files = attached(&ran.err);
    let words: Vec<&str> = files.iter().map(|(_, words)| words.as_str()).collect();
    assert_eq!(
        words,
        [
            "test/widget/card.png before",
            "test/widget/card.png after",
            "test/goldens/home.png before",
            "test/goldens/home.png after"
        ]
    );
    let files = files.get(2..).ok_or("no home pictures")?;
    let red = [230, 0, 0, 255];
    for (file, words) in files {
        assert_eq!(colour(file, 284, 240)?, red, "{words}: left edge");
        assert_eq!(colour(file, 360, 188)?, red, "{words}: top edge");
        assert_eq!(colour(file, 100, 100)?, [255; 4], "{words}: far away");
    }
    let inside = |file: &str| colour(file, 360, 240);
    assert_eq!(inside(&files[0].0)?, [255; 4]);
    assert_eq!(inside(&files[1].0)?, [0, 0, 0, 255]);
    Ok(())
}

#[test]
fn write_measures_scattered_changes_by_their_points_and_boxes_the_five_largest() -> Tested {
    let root = project("request-scattered", "Home", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    for name in ["goldens/dots", "goldens/places"] {
        let file = root.join(format!("test/{name}.png"));
        std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        std::fs::write(file, picture(800, 600, [0; 4])?)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "the first pictures"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    let spots = [
        [96, 96],
        [384, 96],
        [672, 96],
        [96, 384],
        [384, 384],
        [672, 384],
    ];
    // Six dots far apart, three thousandths of the picture in squares, and far less in points.
    let dots = spots.map(|[x, y]| [x, y, x + 4, y + 4]);
    std::fs::write(
        root.join("test/goldens/dots.png"),
        picture_of(800, 600, &dots)?,
    )?;
    let mut places = spots.map(|[x, y]| [x, y, x + 64, y + 64]);
    places[5] = [672, 384, 688, 400];
    std::fs::write(
        root.join("test/goldens/places.png"),
        picture_of(800, 600, &places)?,
    )?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "Dots and places"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let list = "A red box marks what changed:\n\n1. test/goldens/places.png\n\nScreens with only a small change, not shown: 1\n";
    assert!(ran.out.ends_with(list), "{}", ran.out);
    let red = [230, 0, 0, 255];
    for (file, words) in attached(&ran.err) {
        assert_eq!(colour(&file, 92, 128)?, red, "{words}: a large place");
        assert_eq!(colour(&file, 668, 392)?, [255; 4], "{words}: the sixth");
        assert_eq!(colour(&file, 250, 92)?, [255; 4], "{words}: one frame");
    }
    Ok(())
}

/// A picture that takes more than 64 MB to read is attached as it is.
#[test]
fn write_shows_a_picture_too_large_to_read_as_it_is() -> Tested {
    let root = project("request-large", "Large", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let file = root.join("test/goldens/large.png");
    std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
    std::fs::write(&file, picture(4100, 4100, [0; 4])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "white"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    std::fs::write(&file, picture(4100, 4100, [0, 0, 2000, 2000])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "A block"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let files = attached(&ran.err);
    assert_eq!(files.len(), 2, "{}", ran.err);
    assert!(
        files.iter().all(|(file, _)| !file.contains("marked")),
        "{files:?}"
    );
    Ok(())
}

/// A tall picture that turns wide is not walked point by point over a screen that neither of the two holds.
#[test]
fn write_counts_a_screen_of_very_different_sides_as_changed_at_once() -> Tested {
    let root = project("request-sides", "Sides", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let file = root.join("test/goldens/line.png");
    std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
    std::fs::write(&file, picture(1, 200_000, [0; 4])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "tall"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    std::fs::write(&file, picture(200_000, 1, [0; 4])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "wide"])?;

    let start = std::time::Instant::now();
    let ran = request(&root, &["write", "--base", "main"])?;
    let taken = start.elapsed();
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(ran.out.contains("1. test/goldens/line.png"), "{}", ran.out);
    assert!(taken.as_secs() < 30, "{taken:?}");
    Ok(())
}

/// A picture of one colour, with a block of another.
fn painted(page: [u8; 3], block: [u8; 3], area: [u32; 4]) -> Result<Vec<u8>, Box<dyn Error>> {
    let [left, top, right, bottom] = area;
    let mut points = Vec::new();
    for y in 0..600 {
        for x in 0..800 {
            let is_block = (left..right).contains(&x) && (top..bottom).contains(&y);
            points.extend(if is_block { block } else { page });
            points.push(255);
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 800, 600);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&points)?;
    writer.finish()?;
    Ok(file)
}

/// A new shade of a button or of the page is plain to see, and the noise of smoothed edges is not.
#[test]
fn write_shows_a_plain_new_shade_and_not_the_noise_of_smoothed_edges() -> Tested {
    let (white, blue) = ([255; 3], [0x1a, 0x73, 0xe8]);
    let button = [100, 100, 700, 500];
    let root = project("request-shade", "Shade", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    std::fs::create_dir_all(root.join("test/goldens"))?;
    let cases = [
        ("button", (white, blue), (white, [0x3b, 0x82, 0xf6])),
        ("noise", (white, blue), ([253; 3], [0x1c, 0x75, 0xe6])),
        ("page", (white, white), ([0xdc; 3], [0xdc; 3])),
    ];
    for (name, (page, block), _) in cases {
        let file = root.join(format!("test/goldens/{name}.png"));
        std::fs::write(file, painted(page, block, button)?)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "the first shades"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    for (name, _, (page, block)) in cases {
        let file = root.join(format!("test/goldens/{name}.png"));
        std::fs::write(file, painted(page, block, button)?)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "New shades"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let list = "A red box marks what changed:\n\n1. test/goldens/page.png\n2. test/goldens/button.png\n\nScreens with only a small change, not shown: 1\n";
    assert!(ran.out.ends_with(list), "{}", ran.out);
    Ok(())
}

/// A branch whose changed pictures are all small still tells how many changed, with no Screens part to fill.
#[test]
fn write_counts_small_changes_when_no_screen_is_shown() -> Tested {
    let root = project("request-small", "Small", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let file = root.join("test/goldens/tiny.png");
    std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
    std::fs::write(&file, picture(800, 600, [0; 4])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "white"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    std::fs::write(&file, picture(800, 600, [5, 5, 7, 7])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "A dot"])?;

    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(
        ran.out
            .ends_with("\nScreens with only a small change, not shown: 1\n"),
        "{}",
        ran.out
    );
    assert!(!ran.out.contains("## Screens"), "{}", ran.out);
    assert!(attached(&ran.err).is_empty(), "{}", ran.err);
    Ok(())
}

/// `gh` attaches no file twice, so two screens that look alike still get a file each.
#[test]
fn write_attaches_each_picture_once_when_two_screens_look_alike() -> Tested {
    let root = project("request-alike", "Alike", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let white = picture(800, 600, [0; 4])?;
    let block = picture(800, 600, [300, 200, 420, 280])?;
    for name in ["one", "two"] {
        let file = root.join(format!("test/goldens/{name}.png"));
        std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        std::fs::write(&file, &white)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "white"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    for name in ["one", "two", "three", "four"] {
        std::fs::write(root.join(format!("test/goldens/{name}.png")), &block)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "blocks"])?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let files: Vec<String> = attached(&ran.err)
        .into_iter()
        .map(|(file, _)| file)
        .collect();
    let unique: std::collections::BTreeSet<&String> = files.iter().collect();
    assert_eq!((files.len(), unique.len()), (6, 6), "{}", ran.err);
    Ok(())
}

/// The options of `request write` name files that stay until the request is opened, also after a `look`.
#[test]
fn the_pictures_of_a_request_stay_after_a_look() -> Tested {
    let root = project("request-look", "Kept", &[])?;
    git(&root, &["checkout", "-q", "main"])?;
    let file = root.join("test/goldens/home.png");
    std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
    std::fs::write(&file, picture(800, 600, [0; 4])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "white"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&root, &["checkout", "-q", "-b", "next"])?;
    std::fs::write(&file, picture(800, 600, [300, 200, 420, 280])?)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "a block"])?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let files = attached(&ran.err);
    assert_eq!(files.len(), 2, "{}", ran.err);
    for command in ["check", "look"] {
        let ran = command::program()?
            .args([command, "--base", "main", "--root"])
            .arg(&root)
            .current_dir(&root)
            .output()?;
        assert!(ran.status.success(), "{ran:?}");
    }
    for (file, words) in files {
        assert!(Path::new(&file).is_file(), "{words}: {file} is gone");
    }
    Ok(())
}

/// The reader of the added plans and of the pictures asks Git once for all files, however many the branch changes.
#[test]
fn a_request_of_many_files_starts_git_a_fixed_few_times() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let many: Vec<String> = (0..60)
        .map(|n| format!("src/parts/{n}.txt"))
        .chain((0..30).map(|n| format!("web/icons/{n}.png")))
        .chain((0..30).map(|n| format!("data/{n}.json")))
        .collect();
    let files: Vec<(&str, &str)> = many.iter().map(|path| (path.as_str(), "{}\n")).collect();
    let root = project("request-many-files", "Parts", &files)?;
    // A `git` that writes a line counts each start.
    let bin = root.with_file_name("request-many-files-git");
    let log = root.with_file_name("request-many-files.log");
    std::fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    std::fs::write(
        &wrapper,
        format!("#!/bin/sh\necho \"$*\" >> '{log_path}'\nPATH='{old}' exec git \"$@\"\n"),
    )?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    support::write(&root, "body.md", GOOD)?;
    let asked: [&[&str]; 2] = [
        &["check", "--base", "main", "--file", "body.md"],
        &["write", "--base", "main"],
    ];
    for args in asked {
        std::fs::write(&log, "")?;
        let out = command::program()?
            .arg("request")
            .args(args)
            .arg("--root")
            .arg(&root)
            .current_dir(&root)
            .env("PATH", &path)
            .output()?;
        assert!(out.status.success(), "{args:?}: {:?}", out.stderr);
        let started = std::fs::read_to_string(&log)?;
        let count = started.lines().count();
        assert!((1..=40).contains(&count), "{args:?}: {count}\n{started}");
    }
    Ok(())
}

/// The names of many files go to Git in parts, so no start outgrows the limit of the system.
#[test]
fn a_request_of_more_names_than_one_start_takes_is_written() -> Tested {
    let long = "x".repeat(200);
    let many: Vec<String> = (0..3000).map(|n| format!("data/{long}-{n}.json")).collect();
    let files: Vec<(&str, &str)> = many.iter().map(|path| (path.as_str(), "{}\n")).collect();
    let root = project("request-long-names", "Data", &files)?;
    support::write(&root, "body.md", GOOD)?;
    let program = command::program()?;
    // A low stack limit is a low limit for the arguments of a start, here 512 kB.
    let out = std::process::Command::new("sh")
        .args(["-c", "ulimit -s 2048 && exec \"$0\" \"$@\""])
        .arg(program.get_program())
        .args(["request", "write", "--base", "main", "--root"])
        .arg(&root)
        .current_dir(&root)
        .envs(
            program
                .get_envs()
                .filter_map(|(name, value)| Some((name, value?))),
        )
        .output()?;
    let told = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    Ok(())
}

/// A plan that cannot be read stops with the reason; it does not count as a plan that draws nothing.
#[test]
fn a_plan_that_git_cannot_read_is_named() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let root = project(
        "request-unread-plan",
        "Totals",
        &[("features/total/criteria.json", CRITERIA)],
    )?;
    let bin = root.with_file_name("request-unread-plan-git");
    std::fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\ncase \"$*\" in *cat-file*) echo broken store >&2; exit 128;; esac\nPATH='{old}' exec git \"$@\"\n"
        ),
    )?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    support::write(&root, "body.md", GOOD)?;
    let out = command::program()?
        .args([
            "request", "check", "--base", "main", "--file", "body.md", "--root",
        ])
        .arg(&root)
        .current_dir(&root)
        .env("PATH", &path)
        .output()?;
    let told = String::from_utf8(out.stderr)?;
    assert!(!out.status.success(), "{told}");
    assert!(told.contains("broken store"), "{told}");
    assert!(told.contains("features/total/criteria.json"), "{told}");
    // The guard names the plan too, not the body that it was given.
    let shell = "gh pr create --base main --title Totals --body-file body.md";
    let reason = hook_through(&root, "Bash", &json!({ "command": shell }), Some(&path))?
        .ok_or("no refusal")?;
    for part in ["features/total/criteria.json", "broken store", "git fsck"] {
        assert!(reason.contains(part), "no {part}: {reason}");
    }
    assert!(!reason.contains("body"), "{reason}");
    Ok(())
}

#[test]
fn a_request_carries_the_drawing_of_its_new_plan() -> Tested {
    let drawn = format!("{GOOD}\nHow it works:\n\n```mermaid\nflowchart TD\n  a --> b\n```\n");
    let flow =
        |flow: &str| CRITERIA.replace(r#""criteria":"#, &format!(r#""flow": {flow}, "criteria":"#));
    let plan = flow(r#"["flowchart TD\n  a --> b", "flowchart TD\n  a --> c --> b"]"#);
    let root = project(
        "request-draw-plan",
        "Totals",
        &[
            ("src/total.ts", "export {};\n"),
            ("features/total/criteria.json", &plan),
        ],
    )?;
    refuses(
        &root,
        "main",
        GOOD,
        &["`features/total/criteria.json` draws", "draws nothing"],
    )?;
    passes(&root, "main", &drawn)?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert!(!ran.err.contains("draws nothing"), "{}", ran.err);
    passes(
        &root,
        "main",
        &ran.out.replace("FILL IN: what no check covers", "nothing."),
    )?;
    git(&root, &["branch", "plain", "main"])?;
    support::write(&root, "good.md", GOOD)?;
    support::write(&root, "drawn.md", &drawn)?;
    judged(
        &root,
        &[
            (
                "gh pr create --title x --body-file good.md",
                Some("draws nothing"),
            ),
            ("gh pr create --title x --body-file drawn.md", None),
            (
                "gh pr create --title x --head plain --body-file good.md",
                None,
            ),
            ("gh pr edit 5 --body-file good.md", None),
        ],
    )?;

    let others = [
        ("request-draw-same", flow(r#""It works as before.""#)),
        ("request-draw-none", CRITERIA.to_owned()),
    ];
    for (name, plan) in others {
        let root = project(
            name,
            "Totals",
            &[
                ("src/total.ts", "export {};\n"),
                ("features/total/criteria.json", &plan),
            ],
        )?;
        passes(&root, "main", GOOD)?;
    }
    let old = project(
        "request-draw-old",
        "Totals",
        &[("features/total/criteria.json", &plan)],
    )?;
    git(&old, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(&old, &["checkout", "-q", "-b", "later"])?;
    support::write(&old, "src/sum.ts", "export {};\n")?;
    git(&old, &["add", "-A"])?;
    git(&old, &["commit", "-q", "-m", "Sum"])?;
    passes(&old, "main", GOOD)
}

#[test]
fn write_takes_the_body_from_the_criteria_and_the_commits() -> Tested {
    let root = project(
        "request-write",
        "Count each line\n\nFixes #12 and closes #7, see other/repo#99.",
        &[("features/total/criteria.json", CRITERIA)],
    )?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let body = ran.out;
    for part in [
        "## Summary\n\n- The total counts each line.\n",
        "Undo:\n\n- Revert the merge commit.\n",
        "Not checked: FILL IN",
        "Closes #7\nCloses #12\n",
    ] {
        assert!(body.contains(part), "{part:?} in\n{body}");
    }
    assert!(!body.contains("#99") && !body.contains("#1\n"), "{body}");
    refuses(&root, "main", &body, &["FILL IN"])?;
    let filled = body.replace("FILL IN: what no check covers", "nothing on a phone.");
    passes(&root, "main", &filled)?;

    let other = request(&root, &["write", "--base", "develop"])?;
    assert_eq!(other.code, Some(0), "{}", other.err);
    assert!(other.out.contains("Refs #7\nRefs #12\n"), "{}", other.out);
    assert!(!other.out.contains("Closes"), "{}", other.out);
    Ok(())
}

/// The pictures are a help, so a store of looks that cannot be read leaves them out and keeps the body.
#[test]
fn write_prints_the_body_when_the_pictures_cannot_be_read() -> Tested {
    let root = project(
        "request-no-looks",
        "Count each line",
        &[("features/total/criteria.json", CRITERIA)],
    )?;
    let data = scratch::scratch("request-no-looks-data")?;
    std::fs::create_dir_all(data.join("hard-eng"))?;
    std::fs::write(data.join("hard-eng/looks"), "not a folder")?;
    let out = command::program()?
        .args(["request", "write", "--base", "main", "--root"])
        .arg(&root)
        .current_dir(&root)
        .env("XDG_DATA_HOME", &data)
        .output()?;
    let (body, told) = (
        String::from_utf8(out.stdout)?,
        String::from_utf8(out.stderr)?,
    );
    assert_eq!(out.status.code(), Some(0), "{told}");
    assert!(
        body.starts_with("## Summary\n\n- The total counts each line.\n"),
        "{body}"
    );
    assert!(
        told.contains("the part Screens is left out"),
        "told: {told:?} body: {body:?}"
    );
    Ok(())
}

#[test]
fn write_shows_how_the_way_works_before_and_after() -> Tested {
    let flow =
        |flow: &str| CRITERIA.replace(r#""criteria":"#, &format!(r#""flow": {flow}, "criteria":"#));
    let before = "Before:\n\n```mermaid\nflowchart TD\n  a --> b\n```\n";
    let after = "After:\n\n```mermaid\nflowchart TD\n  a --> c --> b\n```\n";
    let cases = [
        (
            "two",
            flow(r#"["flowchart TD\n  a --> b", "flowchart TD\n  a --> c --> b"]"#),
            vec![before, after],
        ),
        (
            "one",
            flow(r#"["flowchart TD\n  a --> c --> b"]"#),
            vec![after],
        ),
        (
            "same",
            flow(r#""It works as before.""#),
            vec!["How it works:\n\nIt works as before.\n"],
        ),
        ("none", CRITERIA.to_owned(), vec![]),
    ];
    for (name, plan, parts) in cases {
        let root = project(
            &format!("request-flow-{name}"),
            "Count each line",
            &[("features/total/criteria.json", &plan)],
        )?;
        let ran = request(&root, &["write", "--base", "main"])?;
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        assert_eq!(
            ran.out.contains("How it works:"),
            !parts.is_empty(),
            "{}",
            ran.out
        );
        assert_eq!(ran.out.contains("Before:"), name == "two", "{}", ran.out);
        for part in parts {
            assert!(ran.out.contains(part), "{part:?} in\n{}", ran.out);
        }
        let filled = ran
            .out
            .replace("FILL IN: what no check covers", "nothing on a phone.");
        passes(&root, "main", &filled)?;
    }
    Ok(())
}

/// #2056: a rule that only the agent chose reaches the person in the request.
#[test]
fn write_names_each_rule_that_the_plan_assumes() -> Tested {
    let scope = r#""scope": "the total. Assumed: a moved order counts on its old day. Assumed: a trial is no order.""#;
    let plan = CRITERIA.replace(r#""scope": "the total""#, scope);
    let named = "Decided here, because nobody had stated it:\n\n- a moved order counts on its old day.\n- a trial is no order.\n";
    for (name, plan, is_named) in [("with", &*plan, true), ("without", CRITERIA, false)] {
        let root = project(
            &format!("request-assumed-{name}"),
            "Count each line",
            &[("features/total/criteria.json", plan)],
        )?;
        let ran = request(&root, &["write", "--base", "main"])?;
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        assert_eq!(ran.out.contains(named), is_named, "{}", ran.out);
        assert_eq!(ran.out.contains("Decided here"), is_named, "{}", ran.out);
        let filled = ran
            .out
            .replace("FILL IN: what no check covers", "nothing on a phone.");
        passes(&root, "main", &filled)?;
    }
    Ok(())
}

#[test]
fn write_needs_no_branch_name_on_a_detached_head() -> Tested {
    let root = project("request-write-detached", "Count each line, closes #3", &[])?;
    git(&root, &["checkout", "-q", "--detach"])?;
    let ran = request(&root, &["write", "--base", "origin/main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(ran.out.contains("Closes #3\n"), "{}", ran.out);
    Ok(())
}

#[test]
fn write_without_criteria_leaves_a_line_that_check_refuses() -> Tested {
    let root = project("request-write-empty", "Count each line", &[])?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(
        ran.out.starts_with("## Summary\n\n- FILL IN"),
        "{}",
        ran.out
    );
    refuses(&root, "main", &ran.out, &["line 3", "FILL IN"])
}

#[test]
fn a_body_opens_with_a_summary_of_one_to_five_bullets() -> Tested {
    let root = project("request-summary", "x", &[])?;
    passes(&root, "main", GOOD)?;
    passes(
        &root,
        "main",
        "<!-- note -->\n## Summary\n\n* a\n* b\n* c\n* d\n* e\n  * more\n\nUndo: revert.\nNot checked: nothing.\n",
    )?;
    for body in [
        "Text first.\n\n## Summary\n\n- a\n",
        "## Changes\n\n- a\n",
        "# Summary\n\n- a\n",
        "## Summary\n\nText.\n",
        "## Summary\n",
        "## Summary\n\n1. a\n",
        "<div>Intro.</div>\n\n## Summary\n\n- a\n",
        "<details>\n\nIntro.\n\n</details>\n\n## Summary\n\n- a\n",
        "## Summary\n\n- a\n- b\n- c\n- d\n- e\n- f\n",
        "",
    ] {
        refuses(&root, "main", body, &["`## Summary`"])?;
    }
    Ok(())
}

#[test]
fn a_long_sentence_or_paragraph_is_named_and_other_forms_are_not_measured() -> Tested {
    let root = project("request-sentences", "x", &[])?;
    let long = "word ".repeat(21);
    let twenty = "word ".repeat(20);
    passes(
        &root,
        "main",
        &format!("{GOOD}\n{twenty}. {twenty}. One. Two.\n"),
    )?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nIt is here: {long}end.\n"),
        &["line 9", "20 words", "It is here"],
    )?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nA wrapped sentence {twenty}\nruns on.\n"),
        &["line 9", "20 words"],
    )?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nOne. Two. Three. Four. Five.\n"),
        &["line 9", "4 sentences"],
    )?;
    for skipped in [
        format!("- {long}\n"),
        format!("> {long}\n"),
        format!("```\n{long}\n```\n"),
        format!("```mermaid\n{long}\n```\n"),
        format!("| a |\n|---|\n| {long} |\n"),
        format!("<details>\n<summary>more</summary>\n\n{long}\n\n</details>\n"),
        format!("See [{long}](https://example.invalid/a).\n"),
        format!("Run `{long}` now.\n"),
        "Undo: a b c d e f g h i j k l.\nNot checked: a b c d e f g h i j.\n".to_owned(),
    ] {
        passes(&root, "main", &format!("{GOOD}\n{skipped}"))?;
    }
    Ok(())
}

#[test]
fn a_body_says_how_to_go_back_and_what_nobody_checked() -> Tested {
    let root = project("request-owed", "x", &[])?;
    let short = "## Summary\n\n- The total now counts each line.\n";
    refuses(&root, "main", short, &["`Undo:`", "`Not checked:`"])?;
    let as_headings =
        format!("{short}\n## Undo\n\nRevert the merge.\n\n**Not checked:** nothing.\n");
    passes(&root, "main", &as_headings)
}

#[test]
fn a_body_has_a_size_and_a_line_limit() -> Tested {
    let root = project("request-size", "x", &[])?;
    let line = "x".repeat(600);
    passes(&root, "main", &format!("{GOOD}\n```\n{line}\n```\n"))?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\n```\n{line}x\n```\n"),
        &["line 10", "600"],
    )?;
    let many = format!("- {}\n", "y".repeat(500)).repeat(13);
    refuses(&root, "main", &format!("{GOOD}\n{many}"), &["6000 visible"])?;
    passes(
        &root,
        "main",
        &format!("{GOOD}\n<details>\n\n{many}\n</details>\n"),
    )?;
    passes(&root, "main", &format!("{GOOD}\n<!--\n{many}-->\n"))?;
    let nodes: String = (0..800)
        .map(|at| format!("  n{at} --> n{}\n", at + 1))
        .collect();
    passes(
        &root,
        "main",
        &format!("{GOOD}\n```mermaid\nflowchart TD\n{nodes}```\n"),
    )?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\n```text\n{nodes}```\n"),
        &["6000 visible"],
    )
}

#[test]
fn a_closing_word_needs_the_default_branch() -> Tested {
    let root = project("request-closes", "x", &[])?;
    for said in [
        "close #4",
        "Closes: #4",
        "closed #4",
        "fix #4",
        "Fixes owner/name#4",
        "fixed https://github.com/owner/name/issues/4",
        "resolve GH-4",
        "resolves [#4](https://example.invalid/4)",
        "resolved [this](https://github.com/owner/name/issues/4)",
        "**Closes** #4",
        "> closes #4",
        "- closes #4",
        "<!-- closes #4 -->",
    ] {
        let body = format!("{GOOD}\n{said}\n");
        passes(&root, "main", &body)?;
        passes(&root, "origin/main", &body)?;
        refuses(&root, "develop", &body, &["line 9", "Refs #N"])?;
    }
    for said in [
        "Refs #4",
        "`closes #4`",
        "```\ncloses #4\n```",
        "This closes the gap in item 4.",
        "prefix #4",
        "The fix\n\n#4 is next.",
    ] {
        passes(&root, "develop", &format!("{GOOD}\n{said}\n"))?;
    }
    git(&root, &["remote", "set-head", "origin", "--delete"])?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nCloses #4\n"),
        &["set-head"],
    )
}

#[test]
fn a_home_folder_path_is_refused_and_each_fault_is_named_at_once() -> Tested {
    let root = project("request-home", "x", &[])?;
    for path in [
        "/home/someone/a",
        "/Users/someone/a",
        "C:\\Users\\someone\\a",
        "file:///home/someone",
    ] {
        refuses(
            &root,
            "main",
            &format!("{GOOD}\n```\n{path}\n```\n"),
            &["line 10", "home folder"],
        )?;
    }
    for text in [
        "~/.config/x",
        "https://example.invalid/home/a",
        "src/home/a.rs",
        "/rooted/a",
        "/root/.cache",
        "/home/settings",
        "GET /Users/42",
        "/home/index.html",
    ] {
        passes(&root, "main", &format!("{GOOD}\n```\n{text}\n```\n"))?;
    }
    let body = "Intro. Two. Three. Four. Five.\n\ncloses #4\n\n/home/someone/a\n\n- FILL IN: x\n";
    refuses(
        &root,
        "develop",
        body,
        &[
            "line 1: ",
            "`## Summary`",
            "4 sentences",
            "line 3: ",
            "line 5: ",
            "line 7: ",
        ],
    )
}

/// A project whose task branch lost its first commit to an amend, with the ID of that commit.
fn amended(name: &str) -> Result<(PathBuf, String), Box<dyn Error>> {
    let root = project(name, "x", &[])?;
    let lost = hard_eng::git::resolve(&root, "HEAD")?;
    git(&root, &["commit", "-q", "--amend", "-m", "another text"])?;
    Ok((root, lost))
}

#[test]
fn a_commit_that_no_branch_holds_is_named_with_its_line() -> Tested {
    let (root, lost) = amended("request-lost-commit")?;
    // Without a letter a short id reads as a number.
    let letter = lost.find(|one: char| one.is_ascii_alphabetic());
    let short = lost.get(..9.max(letter.ok_or("an id of digits only")? + 1));
    let short = short.ok_or("a commit has 40 digits")?;
    for text in [
        format!("It follows {lost}."),
        format!("- made in `{short}`"),
        format!("| a |\n| --- |\n| {short} |"),
        format!("Range {short}..HEAD holds it."),
    ] {
        let last = 8 + text.lines().count();
        refuses(
            &root,
            "main",
            &format!("{GOOD}\n{text}\n"),
            &[
                &format!("line {last}: "),
                "which no branch or tag of this clone holds",
            ],
        )?;
    }
    let list = format!("{GOOD}\n- add\n- {short}\n- fed\n");
    refuses(&root, "main", &list, &["line 10: "])?;
    support::write(&root, "lost.md", &format!("{GOOD}\nIt follows {lost}.\n"))?;
    let create = "gh pr create --base main --title x --body-file lost.md";
    let part = "which no branch or tag of this clone holds";
    judged(&root, &[(create, Some(part))])
}

#[test]
fn an_id_that_a_reader_can_find_or_that_names_no_commit_here_passes() -> Tested {
    let (root, lost) = amended("request-other-ids")?;
    let task = hard_eng::git::resolve(&root, "HEAD")?;
    let main = hard_eng::git::resolve(&root, "main")?;
    let digest = "4a5b6c7d".repeat(8);
    let elsewhere = "0123456789abcdef0123456789abcdef01234567";
    for text in [
        format!("It holds {task} and {main}."),
        format!("Moved to {elsewhere}, digest {digest}, colour decade0."),
        format!("See https://example.invalid/o/r/commit/{lost} for it."),
        format!("See [the fix {lost}](https://example.invalid/o/r/commit/{lost})."),
        format!("The fork has o/r@{lost}."),
        format!("```\nHEAD is now at {lost} x\n```"),
        format!("<!-- made from {lost} -->"),
    ] {
        passes(&root, "main", &format!("{GOOD}\n{text}\n"))?;
    }
    let body = format!("{GOOD}\nIt follows {lost}.\n");
    refuses(&root, "main", &body, &["line 9: "])?;
    git(&root, &["update-ref", "refs/remotes/origin/theirs", &lost])?;
    passes(&root, "main", &body)
}

#[test]
fn the_id_of_an_agent_session_is_refused_in_the_text_and_passes_in_a_link() -> Tested {
    let root = project("request-session", "x", &[])?;
    let session = format!("session_{}", "01AbCdEfGhJkLmNpQrStUvWx");
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nMade in {session}.\n"),
        &["line 9: ", "ID of an agent session"],
    )?;
    for text in [
        format!("https://example.invalid/code/{session}"),
        "The field session_01 is new.".into(),
    ] {
        passes(&root, "main", &format!("{GOOD}\n{text}\n"))?;
    }
    Ok(())
}

#[test]
fn a_picture_with_a_local_path_passes_when_the_file_exists() -> Tested {
    let root = project("request-picture", "x", &[("shots/after.png", "png")])?;
    passes(
        &root,
        "main",
        &format!("{GOOD}\nAfter: ![a](shots/after.png)\n"),
    )?;
    passes(
        &root,
        "main",
        &format!("{GOOD}\n![a](https://example.invalid/a.png)\n"),
    )?;
    passes(&root, "main", &format!("{GOOD}\nBefore: the old flow.\n"))?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nBefore: ![b](shots/before.png)\n"),
        &["line 9", "shots/before.png"],
    )
}

fn hook(root: &Path, shell: &str) -> Result<Option<String>, Box<dyn Error>> {
    hook_of(root, "Bash", &json!({ "command": shell }))
}

fn hook_of(root: &Path, tool: &str, input: &Value) -> Result<Option<String>, Box<dyn Error>> {
    hook_through(root, tool, input, None)
}

/// The hook with another `PATH`, as one whose Git fails.
fn hook_through(
    root: &Path,
    tool: &str,
    input: &Value,
    path: Option<&str>,
) -> Result<Option<String>, Box<dyn Error>> {
    let input = json!({
        "session_id": "abc123",
        "transcript_path": "/transcripts/abc123.jsonl",
        "cwd": root,
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": tool,
        "tool_input": input,
        "tool_use_id": "toolu_01"
    });
    let mut program = command::program()?;
    program.arg("hook").env("CLAUDE_PROJECT_DIR", root);
    program.env("HOME", root);
    if let Some(path) = path {
        program.env("PATH", path);
    }
    let mut child = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(input.to_string().as_bytes())?;
    let out = child.wait_with_output()?;
    assert_eq!(out.status.code(), Some(0), "{input}: {:?}", out.stderr);
    if out.stdout.is_empty() {
        return Ok(None);
    }
    let reply: Value = serde_json::from_slice(&out.stdout)?;
    let reason = reply.pointer("/hookSpecificOutput/permissionDecisionReason");
    Ok(Some(
        reason.and_then(Value::as_str).ok_or("reason")?.to_owned(),
    ))
}

fn judged(root: &Path, rows: &[(&str, Option<&str>)]) -> Tested {
    let mut wrong = Vec::new();
    for (shell, expected) in rows {
        let found = hook(root, shell)?;
        let right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(part)) => reason.contains(part),
            _ => false,
        };
        if !right {
            wrong.push(format!(
                "{shell}\n  expected {expected:?}\n  found {found:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

fn with_bodies(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = project(name, "x", &[])?;
    support::write(&root, "good.md", GOOD)?;
    support::write(&root, "bad.md", "Some text.\n")?;
    support::write(&root, "closes.md", &format!("{GOOD}\nCloses #4\n"))?;
    let screens =
        "\n## Screens\n\nThe pictures below show each screen before and then after:\n\n1. home\n";
    support::write(&root, "screens.md", &format!("{GOOD}{screens}"))?;
    let shown = "![home after](https://github.com/user-attachments/assets/1)\n";
    support::write(&root, "shown.md", &format!("{GOOD}{screens}{shown}"))?;
    Ok(root)
}

const NO_SUMMARY: &str = "`## Summary`";
const DRAFT: &str = "Open it ready";
const UNREADABLE: &str = "cannot read the body";
const NO_PICTURES: &str = "The part Screens shows no picture";

#[test]
fn the_guard_judges_the_body_that_a_request_command_sets() -> Tested {
    let root = with_bodies("request-guard")?;
    let absolute = format!(
        "cd src && gh pr create -F {}/bad.md",
        hard_eng::git::shown(&root)
    );
    let heredoc = format!("gh pr create -t x --body \"$(cat <<'EOF'\n{GOOD}EOF\n)\"");
    let literal = format!("glab mr create -t x -d '{GOOD}'");
    judged(
        &root,
        &[
            (
                "gh pr create --title x --attach shot.png --body-file bad.md",
                Some(NO_SUMMARY),
            ),
            (
                "gh pr create --title x --body-file bad.md",
                Some(NO_SUMMARY),
            ),
            ("gh pr new -F bad.md", Some(NO_SUMMARY)),
            ("gh pr create --body-file=good.md", None),
            (&heredoc, None),
            ("gh pr create --body 'Some text.'", Some(NO_SUMMARY)),
            ("gh pr create -b 'Some text.'", Some(NO_SUMMARY)),
            ("gh pr create --body \"$(cat bad.md)\"", Some(NO_SUMMARY)),
            ("gh pr create --body \"$(cat good.md)\"", None),
            ("gh pr edit 5 --body-file bad.md", Some(NO_SUMMARY)),
            ("gh pr edit 5 --body 'Some text.'", Some(NO_SUMMARY)),
            (
                "glab mr create --description 'Some text.'",
                Some(NO_SUMMARY),
            ),
            ("glab mr update 5 -d 'Some text.'", Some(NO_SUMMARY)),
            (&literal, None),
            ("bash -c 'gh pr create -F bad.md'", Some(NO_SUMMARY)),
            (&absolute, Some(NO_SUMMARY)),
            ("gh pr create --body \"$BODY\"", Some(UNREADABLE)),
            ("gh pr create --body-file -", Some(UNREADABLE)),
            ("cat bad.md | gh pr create --body-file -", Some(UNREADABLE)),
            ("gh pr create --body-file \"$F\"", Some(UNREADABLE)),
            ("gh pr create --body-file none.md", Some(UNREADABLE)),
            ("cd src && gh pr create --body-file ../good.md", None),
            (
                "cd src && gh pr create --body-file ../bad.md",
                Some(NO_SUMMARY),
            ),
            (
                "cd src && gh pr create --body-file good.md",
                Some(UNREADABLE),
            ),
            (
                "echo x > good.md && gh pr create --body-file good.md",
                Some(UNREADABLE),
            ),
            ("gh pr create --fill", None),
            ("gh pr create --web", None),
            ("gh pr edit 5 --add-label docs", None),
            ("glab mr update 5 --label docs", None),
            ("gh pr view 5 --json body", None),
            ("gh issue create --body 'Some text.'", None),
            ("echo 'gh pr create --body x'", None),
            ("gh pr create --draft --body-file good.md", Some(DRAFT)),
            ("gh pr create -d --fill", Some(DRAFT)),
            ("glab mr create --draft --fill", Some(DRAFT)),
            ("glab mr create --wip -d 'x'", Some(DRAFT)),
            ("gh pr create --draft=false --body-file good.md", None),
            ("gh pr create -F closes.md", None),
            ("gh pr create -F screens.md", Some(NO_PICTURES)),
            (
                "gh pr create -F screens.md --attach 'a.png#home after'",
                None,
            ),
            ("gh pr edit 5 -F shown.md", None),
            ("gh pr create -B main -F closes.md", None),
            ("gh pr create --base develop -F closes.md", Some("Refs #N")),
            ("glab mr create -b develop -d 'closes #4'", Some("Refs #N")),
            ("gh pr edit 5 -F closes.md", Some("--base")),
            ("gh pr edit 5 --base main -F closes.md", None),
            ("gh pr create -R other/place -F bad.md", None),
            ("gh pr create --repo=other/place --draft", None),
            ("GH_REPO=other/place gh pr create -F bad.md", None),
            ("gh pr create -R own/repo -F bad.md", Some(NO_SUMMARY)),
            (
                "gh -R example.invalid/own/repo pr create -F bad.md",
                Some(NO_SUMMARY),
            ),
        ],
    )
}

#[test]
fn the_guard_judges_a_body_when_git_cannot_name_the_remotes() -> Tested {
    let root = with_bodies("request-guard-no-git")?;
    let mut config = std::fs::read_to_string(root.join(".git/config"))?;
    config.push_str("[broken\n");
    std::fs::write(root.join(".git/config"), config)?;
    judged(&root, &[("gh pr create -F bad.md", Some(NO_SUMMARY))])
}

#[test]
fn the_guard_judges_a_pull_request_that_gh_api_creates() -> Tested {
    let root = with_bodies("request-guard-api")?;
    judged(
        &root,
        &[
            (
                "gh api repos/own/repo/pulls -f title=x -f head=task -f base=main -f body='Some text.'",
                Some(NO_SUMMARY),
            ),
            (
                "gh api -X POST 'repos/{owner}/{repo}/pulls' -F body=@bad.md -f base=main",
                Some(NO_SUMMARY),
            ),
            (
                "gh api repos/own/repo/pulls -F body=@good.md -f base=main",
                None,
            ),
            (
                "gh api repos/own/repo/pulls -F body=@good.md -F draft=true",
                Some(DRAFT),
            ),
            (
                "gh api repos/own/repo/pulls -F body=@closes.md -f base=develop",
                Some("Refs #N"),
            ),
            (
                "gh api repos/own/repo/pulls -f body=\"$BODY\"",
                Some(UNREADABLE),
            ),
            ("gh api repos/other/place/pulls -f body='Some text.'", None),
            ("gh api repos/own/repo/pulls", None),
            (
                "gh api repos/own/repo/pulls/5/comments -f body='Some text.'",
                None,
            ),
        ],
    )
}

#[test]
fn a_body_file_below_the_home_folder_is_read_where_the_shell_would_expand_it() -> Tested {
    let root = with_bodies("request-guard-home")?;
    judged(
        &root,
        &[
            ("gh pr create -F ~/good.md", None),
            ("gh pr create -F ~/bad.md", Some(NO_SUMMARY)),
            ("gh pr create --body \"$(cat ~/bad.md)\"", Some(NO_SUMMARY)),
            ("gh pr create --body \"$(< ~/bad.md)\"", Some(NO_SUMMARY)),
            ("gh pr create -F '~/good.md'", Some(UNREADABLE)),
        ],
    )
}

#[test]
fn only_a_write_or_a_cd_before_the_request_in_its_shell_counts() -> Tested {
    let root = with_bodies("request-guard-order")?;
    support::write(&root, "src/bad.md", "Some text.\n")?;
    let absolute = format!(
        "cd src && echo x > good.md && gh pr create -F {}/src/good.md",
        hard_eng::git::shown(&root)
    );
    judged(
        &root,
        &[
            ("gh pr create -F good.md && cd src", None),
            ("(cd src; ls); gh pr create -F good.md", None),
            ("x=$(cd src && ls); gh pr create -F good.md", None),
            ("cd src | cat; gh pr create -F good.md", None),
            ("cd src & gh pr create -F good.md", None),
            ("bash -c 'cd src'; gh pr create -F good.md", None),
            ("gh pr create -F good.md > /tmp/good.md", None),
            ("gh pr create -F good.md && echo x > good.md", None),
            ("gh pr create -F good.md | tee good.md", None),
            ("echo x > /tmp/good.md && gh pr create -F good.md", None),
            ("echo x > src/good.md; gh pr create -F good.md", None),
            (
                "echo x > ./good.md; gh pr create -F good.md",
                Some(UNREADABLE),
            ),
            (
                "(echo x > good.md); gh pr create -F good.md",
                Some(UNREADABLE),
            ),
            ("> good.md gh pr create -F good.md", Some(UNREADABLE)),
            (
                "echo x | tee ~/good.md; gh pr create -F good.md",
                Some(UNREADABLE),
            ),
            (&absolute, Some(UNREADABLE)),
            (
                "(cd src && echo x > bad.md); gh pr create -F src/bad.md",
                Some("writes its file"),
            ),
            ("cd src && gh pr create -F good.md", Some("after `cd`")),
            ("(cd src && gh pr create -F good.md)", Some("after `cd`")),
            (
                "cd src && bash -c 'gh pr create -F good.md'",
                Some("after `cd`"),
            ),
            ("eval 'cd src' && ls", None),
        ],
    )
}

#[test]
fn a_request_through_a_connected_tool_is_judged_as_one_of_the_command_line() -> Tested {
    let root = with_bodies("request-tool")?;
    let homes = format!("{GOOD}\nRead /home/someone/a.\n");
    let own = |body: &str| json!({ "owner": "own", "repo": "repo", "title": "It's", "head": "a", "base": "main", "body": body });
    let changed = json!({ "owner": "own", "repo": "repo", "pullNumber": 4, "body": homes });
    let merge = json!({ "owner": "own", "repo": "repo", "pullNumber": 4 });
    let elsewhere = json!({ "owner": "x", "repo": "y", "pullNumber": 4 });
    let other = json!({ "owner": "x", "repo": "y", "title": "t", "head": "a", "base": "main", "body": homes });
    for (tool, input, expected) in [
        ("create_pull_request", own(&homes), Some("home folder")),
        ("create_pull_request", own(GOOD), None),
        ("create_pull_request", other, None),
        ("update_pull_request", changed, Some("home folder")),
        ("merge_pull_request", merge.clone(), Some("hard-eng merge")),
        ("merge_pull_request", elsewhere, None),
        ("get_pull_request", merge, None),
    ] {
        let found = hook_of(&root, &format!("mcp__github__{tool}"), &input)?;
        let is_right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(part)) => reason.contains(part),
            _ => false,
        };
        assert!(is_right, "{tool} {input}: {found:?}");
    }
    Ok(())
}

#[test]
fn a_request_of_another_repository_is_known_by_its_address_and_by_an_export() -> Tested {
    let root = with_bodies("request-guard-other")?;
    judged(
        &root,
        &[
            (
                "gh pr edit https://github.com/other/thing/pull/5 --body hello",
                None,
            ),
            (
                "gh pr edit https://example.invalid/own/repo/pull/5 -R other/thing --body hello",
                Some(NO_SUMMARY),
            ),
            (
                "glab mr update https://gitlab.com/other/thing/-/merge_requests/5 -d hello",
                None,
            ),
            ("export GH_REPO=other/thing; gh pr create -F bad.md", None),
            ("export GH_REPO=other/thing && gh pr create -F bad.md", None),
            (
                "(export GH_REPO=other/thing); gh pr create -F bad.md",
                Some(NO_SUMMARY),
            ),
            (
                "gh pr create -F bad.md; export GH_REPO=other/thing",
                Some(NO_SUMMARY),
            ),
            (
                "export GH_REPO=other/thing; unset GH_REPO; gh pr create -F bad.md",
                Some(NO_SUMMARY),
            ),
            ("gh pr create -R wn/repo -F bad.md", None),
        ],
    )
}

#[test]
fn glab_closes_with_more_words_than_gh() -> Tested {
    let root = with_bodies("request-guard-glab-words")?;
    for (at, word) in ["Closing", "Fixing", "Resolving", "Implements"]
        .iter()
        .enumerate()
    {
        let file = format!("word{at}.md");
        support::write(&root, &file, &format!("{GOOD}\n{word} #4\n"))?;
        let glab = format!("glab mr create -b develop -d \"$(cat {file})\"");
        let gh = format!("gh pr create -B develop -F {file}");
        judged(&root, &[(&glab, Some("Refs #N")), (&gh, None)])?;
    }
    Ok(())
}

#[test]
fn a_web_route_is_written_with_its_host_and_an_encoded_picture_path_is_read() -> Tested {
    let root = project("request-route", "x", &[("docs/a b/p.png", "png")])?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nOpen `/home/settings/profile`.\n"),
        &["home folder", "example.com/home/settings/profile"],
    )?;
    passes(
        &root,
        "main",
        &format!("{GOOD}\nOpen `example.com/home/settings`.\n"),
    )?;
    passes(&root, "main", &format!("{GOOD}\n![a](docs/a%20b/p.png)\n"))?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\n![a](docs/a%20c/p.png)\n"),
        &["line 9", "docs/a%20c/p.png"],
    )
}

#[test]
fn write_closes_only_what_a_commit_closes() -> Tested {
    let root = project(
        "request-write-open",
        "Count each line\n\nRefs #12. This does not close #30. Fixes: GH-8",
        &[],
    )?;
    for message in [
        "Merge pull request #45 from own/x",
        "Set the colour to #123456 and rank #2 first",
    ] {
        git(&root, &["checkout", "-q", "-b", "side"])?;
        git(&root, &["commit", "-q", "--allow-empty", "-m", "side work"])?;
        git(&root, &["checkout", "-q", "task"])?;
        if message.starts_with("Merge") {
            git(&root, &["merge", "-q", "--no-ff", "-m", message, "side"])?;
        } else {
            git(&root, &["commit", "-q", "--allow-empty", "-m", message])?;
        }
        git(&root, &["branch", "-q", "-D", "side"]).or_else(|_| Ok::<(), Box<dyn Error>>(()))?;
    }
    // `request closes` turns each `Refs` into `Closes`, so an issue that is only named gets `See`.
    for (base, closed) in [("main", "Closes #8"), ("develop", "Refs #8")] {
        let ran = request(&root, &["write", "--base", base])?;
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        let lines: Vec<&str> = ran
            .out
            .lines()
            .filter(|line| line.contains('#') && !line.starts_with("##"))
            .collect();
        assert_eq!(
            lines,
            ["See #2", closed, "See #12", "See #30"],
            "{}",
            ran.out
        );
    }
    let many: String = (1..=7).map(|n| format!("See #{n}\n")).collect();
    passes(&root, "main", &format!("{GOOD}\n{many}"))
}

#[test]
fn write_tells_what_check_would_refuse_in_its_own_body() -> Tested {
    let criteria = CRITERIA.replace(
        "The total counts each line.",
        "The file /home/someone/a is read.",
    );
    let root = project(
        "request-write-fault",
        "x",
        &[("features/total/criteria.json", &criteria)],
    )?;
    let ran = request(&root, &["write", "--base", "main"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(ran.err.contains("home folder"), "{}", ran.err);
    assert!(!ran.err.contains("FILL IN"), "{}", ran.err);
    Ok(())
}

#[test]
fn a_short_form_with_dots_ends_no_sentence() -> Tested {
    let root = project("request-short-forms", "x", &[])?;
    passes(
        &root,
        "main",
        &format!(
            "{GOOD}\nThe menu opens on hover, e.g. on a desktop. It closes on tap, i.e. Escape. Dr. Who vs. U.S. Army. It ran in Dec. 2025.\n"
        ),
    )?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\nOne, two, etc. Three. Four. Five. Six.\n"),
        &["5 sentences"],
    )
}

#[test]
fn a_closing_word_is_found_in_a_table_and_before_a_tag_and_gitlab_words() -> Tested {
    let root = project("request-closing-forms", "x", &[])?;
    for text in ["| a | b |\n|---|---|\n| Fixes #4 | x |", "Closes <b>#4</b>"] {
        refuses(&root, "develop", &format!("{GOOD}\n{text}\n"), &["Refs #N"])?;
    }
    passes(&root, "main", &format!("\u{feff}{GOOD}"))?;
    support::write(&root, "issue.md", &format!("{GOOD}\ncloses issue #4\n"))?;
    judged(
        &root,
        &[(
            "glab mr create -b develop -d \"$(cat issue.md)\"",
            Some("Refs #N"),
        )],
    )
}

#[test]
fn the_guard_judges_a_glab_description_file_and_reads_draft_values() -> Tested {
    let root = with_bodies("request-guard-description-file")?;
    judged(
        &root,
        &[
            (
                "glab mr create -t x --description-file bad.md",
                Some(NO_SUMMARY),
            ),
            (
                "glab mr update 5 --description-file=bad.md",
                Some(NO_SUMMARY),
            ),
            ("glab mr create -t x --description-file good.md", None),
            ("gh pr create --draft=0 -F good.md", None),
            ("gh pr create --draft=False -F good.md", None),
            ("gh pr create --draft=true -F good.md", Some(DRAFT)),
        ],
    )
}

#[test]
fn a_cd_to_the_same_folder_moves_nothing_and_a_wrapped_cd_does() -> Tested {
    let root = with_bodies("request-guard-same-folder")?;
    let here = hard_eng::git::shown(&root);
    let same = format!("cd {here} && gh pr create -F good.md");
    let substituted = format!("cd '{here}/' && gh pr create --body \"$(cat good.md)\"");
    judged(
        &root,
        &[
            (&same, None),
            (&substituted, None),
            ("cd . && gh pr create -F good.md", None),
            (
                "builtin cd src && gh pr create -F good.md",
                Some("after `cd`"),
            ),
            (
                "command cd src; gh pr create -F good.md",
                Some("after `cd`"),
            ),
            ("env -C src gh pr create -F good.md", Some("after `cd`")),
            (
                "env --chdir=src gh pr create -F good.md",
                Some("after `cd`"),
            ),
        ],
    )
}

#[test]
fn a_request_that_brings_waiting_work_into_the_default_branch_is_refused() -> Tested {
    let root = with_bodies("request-guard-waiting")?;
    judged(&root, &[("gh pr create -B main -F good.md", None)])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    support::write(&root, "src/total.txt", "2\n")?;
    git(&root, &["commit", "-qam", "more"])?;
    let refused = Some("still waits on `develop`");
    judged(
        &root,
        &[
            ("gh pr create -B main -F good.md", refused),
            ("gh pr create -F good.md", refused),
            ("glab mr create -b main --description-file good.md", refused),
            ("gh pr create -B develop -F good.md", None),
            ("gh pr create -B main -H task -F good.md", refused),
            ("gh pr create -B main -H develop -F good.md", None),
            (
                "gh pr create --base main --head release/1.2 -F good.md",
                None,
            ),
            ("gh pr create -B main -H someone:task -F good.md", None),
            (
                "glab mr create -s develop -b main --description-file good.md",
                None,
            ),
            (
                "glab mr create --source-branch task -b main --description-file good.md",
                refused,
            ),
            ("gh pr edit 5 -B main -F good.md", None),
        ],
    )?;
    git(&root, &["checkout", "-q", "-b", "hotfix/a", "origin/main"])?;
    support::write(&root, "good.md", GOOD)?;
    judged(&root, &[("gh pr create -B main -F good.md", None)])?;
    let work = "refs/remotes/origin/develop";
    git(
        &root,
        &["checkout", "-q", "-f", "-B", "promote-1.2", "task"],
    )?;
    support::write(&root, "good.md", GOOD)?;
    git(&root, &["update-ref", work, "HEAD"])?;
    judged(&root, &[("gh pr create -B main -F good.md", None)])?;
    git(&root, &["checkout", "-q", "-f", "-B", "develop", "task"])?;
    support::write(&root, "good.md", GOOD)?;
    judged(&root, &[("gh pr create -B main -F good.md", None)])
}

/// A request into a branch of a stack waits until the branch holds the newest commit of that base and the setting that
/// each push reads names it.
#[test]
fn a_request_in_a_stack_waits_for_the_newest_base_and_the_setting() -> Tested {
    let root = with_bodies("request-guard-stack")?;
    git(&root, &["update-ref", "refs/remotes/origin/lower", "HEAD"])?;
    // A branch cut from the default branch, as one for a release, shares only landed commits with this one.
    let release = [
        "update-ref",
        "refs/remotes/origin/release",
        "refs/remotes/origin/main",
    ];
    git(&root, &release)?;
    let create = "gh pr create -B lower -F good.md";
    let setting = "run `git config branch.task.gh-merge-base lower`";
    judged(
        &root,
        &[
            (create, Some(setting)),
            ("gh pr create -B main -F good.md", None),
            ("gh pr create -B develop -F good.md", None),
            ("gh pr create -B release -F good.md", None),
            ("gh pr create -B lower -H main -F good.md", None),
        ],
    )?;
    git(&root, &["config", "branch.task.gh-merge-base", "lower"])?;
    judged(&root, &[(create, None), ("gh pr create -F good.md", None)])?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "more"])?;
    git(&root, &["update-ref", "refs/remotes/origin/lower", "HEAD"])?;
    git(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    let behind = Some("run `git fetch origin` and `git rebase origin/lower` on `task`");
    judged(
        &root,
        &[(create, behind), ("gh pr create -F good.md", behind)],
    )?;
    // The branch below is rebased onto a newer default branch: it has not landed, and this branch lacks its newest commit.
    git(
        &root,
        &["checkout", "-q", "--detach", "refs/remotes/origin/main"],
    )?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "newer"])?;
    git(&root, &["cherry-pick", "task"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD~1"])?;
    git(&root, &["update-ref", "refs/remotes/origin/lower", "HEAD"])?;
    git(&root, &["checkout", "-q", "task"])?;
    judged(&root, &[(create, behind)])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "task~1"])?;
    // A release branch cut from the branch for work shares only commits of that branch.
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/release2", "HEAD"],
    )?;
    judged(&root, &[("gh pr create -B release2 -F good.md", None)])
}

/// A branch below that landed by a squash and stays on origin gets the step of the push, not a rebase onto it.
#[test]
fn a_request_into_a_landed_branch_below_names_the_way_into_the_default_branch() -> Tested {
    let root = with_bodies("request-guard-stack-landed")?;
    let run = |args: &[&str]| git(&root, args);
    let write = |file: &str, text: &str| -> Tested {
        support::write(&root, file, text)?;
        run(&["add", file])?;
        run(&["commit", "-q", "-m", text])?;
        Ok(())
    };
    run(&["checkout", "-q", "-B", "lower", "main"])?;
    write("lower.txt", "1\n")?;
    run(&["checkout", "-q", "-B", "task"])?;
    write("upper.txt", "1\n")?;
    run(&["checkout", "-q", "lower"])?;
    write("lower.txt", "2\n")?;
    run(&["update-ref", "refs/remotes/origin/lower", "HEAD"])?;
    run(&["checkout", "-q", "--detach", "main"])?;
    run(&["merge", "-q", "--squash", "lower"])?;
    run(&["commit", "-q", "-m", "the squash of lower"])?;
    run(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    run(&["checkout", "-q", "task"])?;
    let create = "gh pr create -B lower -F good.md";
    let old = "the base branch holds every change of origin/lower";
    let rebase = "run `git rebase --onto origin/main ";
    let unset = "`git config --unset branch.task.gh-merge-base`, then open the request into `main`";
    judged(&root, &[(create, Some(old)), (create, Some(rebase))])?;
    run(&["config", "branch.task.gh-merge-base", "lower"])?;
    let typed = "gh pr create -F good.md";
    judged(&root, &[(create, Some(rebase)), (typed, Some(unset))])?;
    run(&["rebase", "-q", "--onto", "origin/main", "task~1"])?;
    let only = "Next step: run `git config --unset branch.task.gh-merge-base`, then open the request into `main`.";
    judged(&root, &[(create, Some(only)), (typed, Some(only))])
}

/// A branch that is behind its base and lacks the setting hears both in one refusal, not one on each run.
#[test]
fn a_request_in_a_stack_names_every_stack_fault_at_once() -> Tested {
    let root = with_bodies("request-guard-stack-both")?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "more"])?;
    git(&root, &["update-ref", "refs/remotes/origin/lower", "HEAD"])?;
    git(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    let create = "gh pr create -B lower -F good.md";
    let rebase = "run `git fetch origin` and `git rebase origin/lower` on `task`";
    let setting = "`git config branch.task.gh-merge-base lower`";
    judged(&root, &[(create, Some(rebase))])?;
    judged(&root, &[(create, Some(setting))])
}

#[test]
fn the_guard_takes_the_base_that_gh_takes_and_names_an_unknown_default() -> Tested {
    let root = with_bodies("request-guard-merge-base")?;
    judged(&root, &[("gh pr create -F closes.md", None)])?;
    git(&root, &["config", "branch.task.gh-merge-base", "develop"])?;
    judged(
        &root,
        &[
            ("gh pr create -F closes.md", Some("the base is `develop`")),
            ("gh pr create -B main -F closes.md", None),
            ("gh pr edit 5 -F closes.md", Some("the request already has")),
        ],
    )?;
    git(&root, &["config", "--unset", "branch.task.gh-merge-base"])?;
    git(&root, &["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
    judged(
        &root,
        &[(
            "gh pr create -F closes.md",
            Some("default branch of `origin` is not known"),
        )],
    )
}

#[test]
fn write_prints_a_body_that_passes_for_any_number_of_issues() -> Tested {
    for count in [1, 5, 40] {
        let closing: String = (1..=count)
            .map(|n| format!("Fix part, closes #{n}\n"))
            .collect();
        let message = format!("Count each line\n\n{closing}");
        let root = project(&format!("request-write-{count}"), &message, &[])?;
        for base in ["main", "develop"] {
            let ran = request(&root, &["write", "--base", base])?;
            assert_eq!(ran.code, Some(0), "{}", ran.err);
            let body = ran
                .out
                .replace("FILL IN: what changes for the user", "The total.")
                .replace("FILL IN: what no check covers", "nothing on a phone.");
            assert_eq!(body.matches(" #").count(), count, "{body}");
            passes(&root, base, &body)?;
            support::write(&root, "filled.md", &body)?;
            let shell = format!("gh pr create -B {base} -F filled.md");
            judged(&root, &[(&shell, None)])?;
        }
    }
    Ok(())
}

#[test]
fn a_line_of_one_issue_is_no_sentence() -> Tested {
    let root = project("request-issue-lines", "x", &[])?;
    let four = "One is here. Two is here. Three is here. Four is here.";
    let lines = "Closes #1\nFixes: #2\nResolves GH-3\nrefs #4\nclosed #5";
    passes(&root, "main", &format!("{GOOD}\n{four}\n{lines}\n"))?;
    passes(&root, "main", &format!("{GOOD}\n{lines}\n{four}\n"))?;
    refuses(
        &root,
        "main",
        &format!("{GOOD}\n{lines}\n{four} Five is here.\n"),
        &["5 sentences"],
    )?;
    let said = "Closes #1 for the total.\n".repeat(5);
    refuses(&root, "main", &format!("{GOOD}\n{said}"), &["5 sentences"])
}

fn with_folders(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = with_bodies(name)?;
    for (file, text) in [
        ("one.md", GOOD),
        ("two.md", "Some text.\n"),
        ("docs/one.md", "Some text.\n"),
        ("docs/two.md", GOOD),
        ("docs/good.md", GOOD),
    ] {
        support::write(&root, file, text)?;
    }
    Ok(root)
}

#[test]
fn a_cd_to_a_literal_folder_is_followed_to_the_body_file() -> Tested {
    let root = with_folders("request-guard-cd")?;
    let shown = hard_eng::git::shown(&root);
    let full = format!("cd {shown} && gh pr create -F good.md");
    let substituted = format!("cd {shown} && gh pr create --body \"$(cat good.md)\"");
    let lost = format!("go() {{ cd src; }}; cd {shown}/docs && go && gh pr create -F two.md");
    let back = format!("cd \"$X\"; cd {shown} && gh pr create -F good.md");
    let again = format!("root() {{ cd {shown}; }}; cd docs && ls; root; gh pr create -F two.md");
    let turns = format!("cd docs; for d in 1 2; do gh pr create -F two.md; cd {shown}; done");
    judged(
        &root,
        &[
            (&full, None),
            (&substituted, None),
            ("cd . && gh pr create -F good.md", None),
            ("cd src && ls && cd .. && gh pr create -F good.md", None),
            ("cd docs && gh pr create -F good.md", None),
            ("cd docs; gh pr create -F two.md", None),
            ("cd docs\ngh pr create -F two.md", None),
            ("cd docs || exit 1; gh pr create -F two.md", None),
            ("(cd docs && gh pr create -F two.md)", None),
            ("cd docs && bash -c 'gh pr create -F two.md'", None),
            ("builtin cd docs && gh pr create -F two.md", None),
            ("command cd docs; gh pr create -F two.md", None),
            ("if true; then cd docs; gh pr create -F two.md; fi", None),
            (
                "cd \"$X\"; cd $PWD/x; gh pr create -F good.md",
                Some("after `cd`"),
            ),
            ("cd docs && gh pr create -F one.md", Some(NO_SUMMARY)),
            ("command cd docs; gh pr create -F one.md", Some(NO_SUMMARY)),
            ("builtin cd docs; gh pr create -F one.md", Some(NO_SUMMARY)),
            (
                "cd docs && gh pr create --body \"$(cat one.md)\"",
                Some(NO_SUMMARY),
            ),
            ("cd docs && gh pr create -F none.md", Some("after `cd`")),
            (&back, None),
            (&lost, Some("after `cd`")),
            (&again, Some("after `cd`")),
            (&turns, Some("after `cd`")),
        ],
    )
}

#[test]
fn a_cd_before_a_pipe_with_a_redirect_is_followed_and_one_in_the_pipe_is_not() -> Tested {
    let root = with_folders("request-guard-cd-pipe")?;
    judged(
        &root,
        &[
            ("cd docs && ls 2>&1 | tail -5; gh pr create -F two.md", None),
            (
                "cd docs && ls 2>/dev/null | tail -5; gh pr create -F one.md",
                Some(NO_SUMMARY),
            ),
            (
                "cd src && ls 2>&1 | tail -5; cd .. && gh pr create -F good.md",
                None,
            ),
            (
                "ls && cd docs | cat; gh pr create -F two.md",
                Some(NO_SUMMARY),
            ),
            (
                "ls && cd docs 2>&1 | cat; gh pr create -F two.md",
                Some(NO_SUMMARY),
            ),
        ],
    )
}

#[test]
fn a_folder_that_is_not_known_stops_a_relative_body_file() -> Tested {
    let root = with_folders("request-guard-cd-unknown")?;
    let unknown = [
        "cd \"$X\" && gh pr create -F good.md",
        "cd - && gh pr create -F good.md",
        "cd && gh pr create -F good.md",
        "cd -P docs && gh pr create -F good.md",
        "cd do* && gh pr create -F good.md",
        "false || cd docs; gh pr create -F good.md",
        "true && cd docs; gh pr create -F good.md",
        "ls && cd docs || ls; gh pr create -F good.md",
        "if true; then cd docs; fi; gh pr create -F good.md",
        "cd nothere; gh pr create -F good.md",
        "mkdir new && cd new && gh pr create -F ../good.md",
        "for d in docs; do cd $d; done; gh pr create -F good.md",
        "for d in 1 2; do cd docs; gh pr create -F good.md; done",
        "go() { cd docs; }; go; gh pr create -F good.md",
        "pushd docs && gh pr create -F good.md",
        "pushd . && gh pr create -F good.md",
        "pushd . && cd docs && ls && popd && gh pr create -F two.md",
        "cd docs && popd; gh pr create -F two.md",
        "CDPATH=/srv; cd docs && gh pr create -F good.md",
        "eval 'cd docs'; gh pr create -F good.md",
        "eval \"cd $X\" && gh pr create -F good.md",
        "cd \"$X\"; cd docs && gh pr create -F good.md",
        "CDPATH=/srv cd docs && gh pr create -F good.md",
    ];
    let rows: Vec<_> = unknown
        .iter()
        .map(|shell| (*shell, Some("after `cd`")))
        .collect();
    judged(&root, &rows)
}

#[test]
fn a_file_that_the_command_writes_is_not_read_across_a_cd_or_another_shell() -> Tested {
    let root = with_folders("request-guard-cd-written")?;
    let written = [
        "cd docs && echo x > good.md; gh pr create -F good.md",
        "echo x > docs/good.md; cd docs && gh pr create -F good.md",
        "cd docs && echo x > ../good.md && cd .. && gh pr create -F good.md",
        "{ cd docs; ls; } > good.md; gh pr create -F good.md",
        "bash -c 'echo x > good.md'; gh pr create -F good.md",
        "sh -c \"echo x | tee good.md\" && gh pr create -F good.md",
        "bash -c 'cd docs && echo x > good.md'; gh pr create -F good.md",
        "eval 'echo x > good.md'; gh pr create -F good.md",
        "env -C docs bash -c 'echo x > good.md'; gh pr create -F docs/good.md",
        "env bash -c \"bash -c 'echo x > good.md'\"; gh pr create -F good.md",
        "F=good.md; cat > \"$F\" <<'EOF'\nx\nEOF\ngh pr create -F \"$F\"",
        "F=docs/good.md; echo x > $F; cd docs; gh pr create -F good.md",
        "F=good.md; echo x | tee \"$F\"; gh pr create -F good.md",
        "echo x > \"$F\"; gh pr create -F good.md",
    ];
    let mut rows: Vec<_> = written
        .iter()
        .map(|shell| (*shell, Some("writes its file")))
        .collect();
    rows.push((
        "bash -c 'echo x > /tmp/good.md'; gh pr create -F good.md",
        None,
    ));
    rows.push(("echo x > docs/good.md; gh pr create -F good.md", None));
    rows.push(("L=/tmp/x.log; ls > $L; gh pr create -F good.md", None));
    rows.push(("ls > \"$TMPDIR/x.log\"; gh pr create -F good.md", None));
    judged(&root, &rows)
}

#[test]
fn the_folder_of_the_shell_and_cat_of_a_redirect_are_read() -> Tested {
    let root = with_folders("request-guard-pwd")?;
    judged(
        &root,
        &[
            ("gh pr create --body-file \"$PWD/good.md\"", None),
            ("gh pr create -F $PWD/good.md", None),
            ("gh pr create -F \"${PWD}/two.md\"", Some(NO_SUMMARY)),
            ("gh pr create --body \"$(cat \"$PWD/good.md\")\"", None),
            (
                "gh pr create --body \"$(cat \"$PWD/two.md\")\"",
                Some(NO_SUMMARY),
            ),
            (
                "cd docs && gh pr create -F \"$PWD/one.md\"",
                Some(NO_SUMMARY),
            ),
            ("cd docs && gh pr create -F \"$PWD/two.md\"", None),
            ("gh pr create --body \"$(cat < good.md)\"", None),
            ("gh pr create --body \"$(cat < two.md)\"", Some(NO_SUMMARY)),
            (
                "PWD=/srv; gh pr create -F \"$PWD/good.md\"",
                Some(UNREADABLE),
            ),
            (
                "cd \"$X\"; gh pr create -F \"$PWD/good.md\"",
                Some(UNREADABLE),
            ),
            ("gh pr create -F \"$OTHER/good.md\"", Some(UNREADABLE)),
            ("gh pr create -F '$PWD/good.md'", Some(UNREADABLE)),
            (
                "echo x > \"$PWD/good.md\"; gh pr create -F good.md",
                Some("writes its file"),
            ),
            ("gh pr create --body \"$(cat good.md < two.md)\"", None),
        ],
    )
}

#[test]
fn a_flowchart_whose_labels_github_can_cut_off_is_a_fault_until_its_lines_are_short() -> Tested {
    let root = project("request-flowchart", "x", &[])?;
    let draw = |first: &str, label: &str| {
        format!("{GOOD}\n```mermaid\n{first}flowchart LR\n  A[{label}] --> B{{\"no\"}}\n```\n")
    };
    let long = "A request into main";
    refuses(
        &root,
        "main",
        &draw("", long),
        &["line 11", "cut off the label", long, "<br/>"],
    )?;
    refuses(
        &root,
        "main",
        &draw("", "\"one<br/>a second line of it\""),
        &["cut off"],
    )?;
    let setting = "%%{init: {\"htmlLabels\": false, \"flowchart\": {\"htmlLabels\": false}}}%%\n";
    passes(&root, "main", &draw(setting, long))?;
    passes(
        &root,
        "main",
        &draw("", "\"<b>A new request</b><br/>into main\""),
    )?;
    refuses(&root, "main", &draw("", "Wrong commands"), &["at most 13"])?;
    let front = "---\nconfig:\n  htmlLabels: false\n---\n";
    passes(&root, "main", &draw(front, long))?;
    let sequence = format!(
        "{GOOD}\n```mermaid\nsequenceDiagram\n  A->>B: (a long text of one message)\n```\n"
    );
    passes(&root, "main", &sequence)?;
    passes(&root, "main", &draw("", long).replace("mermaid", "text"))
}

#[test]
fn a_flowchart_is_judged_by_the_text_that_it_shows_and_by_nothing_else() -> Tested {
    let root = project("request-flowchart-text", "x", &[])?;
    let draw = |line: &str| {
        format!("{GOOD}\n```mermaid\nflowchart LR\n  A[one]\n  {line}\n  C[two]\n```\n")
    };
    let (fits, long) = ("x".repeat(21), "x".repeat(22));
    for arrow in [
        "-->|T|",
        "-- T -->",
        "== T ==>",
        "-. T .->",
        "-- \"T\" -->",
        "-- <b>T</b> ---",
    ] {
        let line = |text: &str| draw(&format!("A {} C", arrow.replace('T', text)));
        passes(&root, "main", &line(&fits))?;
        refuses(&root, "main", &line(&long), &[&long, "at most 21"])?;
    }
    for line in [
        "A[\"Read every file (hidden) of it\"]",
        "A@{ shape: rect, label: \"Read every file of it\" }",
        "A(Read every file)",
        "A>Read every file]",
    ] {
        refuses(
            &root,
            "main",
            &draw(line),
            &["line 12: ", "Read every", "at most 13"],
        )?;
    }
    for line in [
        "e1@{ animation: fast, animate: true }",
        "A@{ shape: manual-input }",
        "A --- Store_of_the_proofs[\"one\"] --> C",
        "A --- B[\"the store<br/>of proofs\"]:::blueish --> C",
        "click A \"https://example.com\" \"opens the page (in a new window)\"",
        "subgraph G[A long name of a group]\n  end",
        "A[\"#quot;what#quot; is it\"]",
        "A -->|one| B[\"the store\"] -->|two| C",
        "%% a note (that nobody sees at all)",
        "%%{init: {\n    \"themeVariables\": {\"primaryBorderColor\": \"#ffffff\"}\n  }}%%",
    ] {
        passes(&root, "main", &draw(line))?;
    }
    Ok(())
}
