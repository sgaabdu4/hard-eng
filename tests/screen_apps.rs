mod command;
mod copied;
mod scratch;

use command::program;
use copied::copy_tree;
use hard_eng::record::Record;
use hard_eng::tools;
use hard_eng::verify;
use hard_eng::work::TempFolder;
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type Tested = Result<(), Box<dyn Error>>;

const SERVER: &str = r#"
import { appendFileSync } from "node:fs";
const mark = process.env.MARK;
if (mark) await Bun.write(mark, "started");
Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.PORT),
  async fetch(request) {
    const path = new URL(request.url).pathname;
    if (path === "/end") process.exit(4);
    if (mark && path === "/a.html") await Bun.write(mark, "asked");
    if (path === "/late.js") {
      if (mark) appendFileSync(mark + ".late", "x");
      await Bun.sleep(1600);
      return new Response("", { headers: { "content-type": "text/javascript" } });
    }
    if (path === "/slow") {
      if (mark) await Bun.write(mark, "slow");
      await Bun.sleep(600_000);
    }
    const file = Bun.file("." + (path === "/" ? "/index.html" : path));
    return (await file.exists()) ? new Response(file) : new Response("none", { status: 404 });
  },
});
"#;

const POSTS: &str = r#"
import post from "./app/posts/[id]/page.tsx";
if (process.env.MARK) await Bun.write(process.env.MARK, "started");
const html = (body) => new Response(
  `<!doctype html><html lang=en><meta charset=utf-8><title>t</title><link rel=icon href=data:,>${body}`,
  { headers: { "content-type": "text/html" } },
);
Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.PORT),
  fetch(request) {
    const path = new URL(request.url).pathname;
    if (path === "/") return html("<main>home</main>");
    return path.startsWith("/posts/") ? html(post) : new Response("none", { status: 404 });
  },
});
"#;

fn page(sheet: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>t</title><link rel=icon href=data:,>{sheet}<main>{body}</main>"
    )
}

fn styled(body: &str) -> String {
    page("<link rel=stylesheet href=/style.css>", body)
}

/// c.html with a box of this width, so that one page changes and not the three of the sheet.
fn boxed(width: u32) -> String {
    styled(&format!("<div class=box style=width:{width}px>c</div>"))
}

struct Told {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Told {
    fn says(&self, code: i32, out: &[&str], err: &[&str]) {
        assert_eq!(self.code, Some(code), "{}\n{}", self.out, self.err);
        for text in out {
            assert!(self.out.contains(text), "no {text:?} in:\n{}", self.out);
        }
        for text in err {
            assert!(self.err.contains(text), "no {text:?} in:\n{}", self.err);
        }
    }

    /// The words that the last step says to add.
    fn added(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let words = self
            .err
            .lines()
            .last()
            .and_then(|line| line.split_once("with these words added: "))
            .ok_or_else(|| format!("no words to add in:\n{}", self.err))?
            .1;
        Ok(words.split(' ').map(str::to_owned).collect())
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn data_home() -> Result<PathBuf, Box<dyn Error>> {
    Ok(match std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        Some(home) => PathBuf::from(home).join("hard-eng"),
        None => tools::data_dir_from_env()?,
    })
}

/// One data folder for all tests, copied once.
fn data() -> Result<PathBuf, Box<dyn Error>> {
    static DATA: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let linked = DATA.get_or_init(|| {
        let link = || -> Result<PathBuf, Box<dyn Error>> {
            let data = scratch("screen-apps-data")?;
            for tool in ["tools/bun", "tools/agent-browser"] {
                copy_tree(&data_home()?.join(tool), &data.join("hard-eng").join(tool))?;
            }
            Ok(data)
        };
        link().map_err(|error| error.to_string())
    });
    Ok(linked.clone()?)
}

struct Project {
    top: TempFolder,
    root: PathBuf,
}

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        // A short name, because the browser has a socket below the folder for temporary files.
        let top = TempFolder::create(name)?;
        fs::create_dir(top.path().join("tmp"))?;
        let root = top.path().join("repo");
        fs::create_dir(&root)?;
        let project = Self { top, root };
        git(&project.root, &["init", "-q", "-b", "main"])?;
        project.commit(files)?;
        Ok(project)
    }

    /// An app with no framework: a change of the sheet can alter the three pages that load it.
    fn plain(name: &str) -> Result<Self, Box<dyn Error>> {
        Self::new(
            name,
            &[
                ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
                ("server.ts", SERVER),
                ("README.md", "one\n"),
                ("style.css", ".box { width: 100px }\n"),
                ("index.html", &page("", "home")),
                ("a.html", &styled("a")),
                ("b.html", &styled("b")),
                ("c.html", &styled("<div class=box>c</div>")),
                (
                    "ios/Row.swift",
                    "import SwiftUI\nstruct Row: View { var body: some View { Text(\"a\") } }\n",
                ),
            ],
        )
    }

    fn write(&self, path: &str, text: &str) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        Ok(fs::write(file, text)?)
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        for (path, text) in files {
            self.write(path, text)?;
        }
        git(&self.root, &["add", "-A"])?;
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        self.head()
    }

    fn head(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn mark(&self) -> PathBuf {
        self.top.path().join("mark")
    }

    fn program_in(&self, root: &Path, words: &[&str]) -> Result<Command, Box<dyn Error>> {
        let mut command = program()?;
        command
            .current_dir(root)
            .env("XDG_DATA_HOME", data()?)
            .env("TMPDIR", self.top.path().join("tmp"))
            .env("MARK", self.mark())
            .args(words);
        Ok(command)
    }

    fn screen_in(&self, root: &Path, words: &[&str]) -> Result<Command, Box<dyn Error>> {
        self.program_in(root, &[&["screen"], words].concat())
    }

    fn run_in(&self, root: &Path, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        let out = self.screen_in(root, words)?.output()?;
        self.nothing_is_left()?;
        Ok(Told {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn run(&self, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        self.run_in(&self.root, words)
    }

    fn nothing_is_left(&self) -> Tested {
        for entry in fs::read_dir(self.top.path().join("tmp"))? {
            let name = entry?.file_name();
            assert!(
                !name.as_encoded_bytes().starts_with(b"hard-eng-"),
                "{name:?} is left"
            );
        }
        let trees = git(&self.root, &["worktree", "list", "--porcelain"])?;
        assert!(!trees.contains("hard-eng-"), "{trees}");
        Ok(())
    }

    /// A browser in a folder of its own with no link in it, so that its folder has a digest.
    fn browser(&self) -> Result<String, Box<dyn Error>> {
        let found = match std::env::var("HARD_ENG_TEST_BROWSER") {
            Ok(file) => PathBuf::from(file),
            Err(_) => [
                "/usr/bin/google-chrome",
                "/usr/bin/chromium",
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            ]
            .into_iter()
            .map(PathBuf::from)
            .find(|file| file.is_file())
            .ok_or("no browser is known; give one in HARD_ENG_TEST_BROWSER")?,
        };
        let folder = self.top.path().join("browser");
        fs::create_dir(&folder)?;
        let start = folder.join("browser");
        let script = format!(
            "#!/bin/sh\nexec '{}' \"$@\"\n",
            hard_eng::git::path_text(&found)?
        );
        // A shell writes the file, so that no other thread of this test holds it open when it starts.
        let made = Command::new("sh")
            .args(["-c", "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(&start)
            .arg(script)
            .status()?;
        assert!(made.success(), "{made}");
        Ok(hard_eng::git::path_text(&start)?.to_owned())
    }
}

fn form<'a>(base: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    [&["--from", base, "--start", "server.ts"], more].concat()
}

#[test]
fn the_two_forms_are_not_mixed_and_the_step_names_the_word_to_leave_out() -> Tested {
    let project = Project::plain("sa-mix")?;
    let base = project.head()?;
    project.commit(&[("README.md", "two\n")])?;
    let address = "http://127.0.0.1:3000";
    let mixed = project.run(&form(&base, &["--base", address]))?;
    mixed.says(
        2,
        &[],
        &["Next step: run the same command again without --base"],
    );
    let old = [
        "--base", address, "--head", address, "--route", "/", "--width", "390",
    ];
    let new = project.run(&[&old[..], &["--start", "server.ts"]].concat())?;
    new.says(2, &[], &["--start", "--from"]);
    project
        .run(&["--start", "server.ts"])?
        .says(2, &[], &["--from is missing"]);
    project
        .run(&["--start", "server.ts", "--from"])?
        .says(2, &[], &["--from has no value"]);
    let wait = project.run(&form(&base, &["--wait", "0"]))?;
    wait.says(2, &[], &["--wait must be", "Next step:"]);
    project
        .run(&form(&base, &["--steps-keep-data"]))?
        .says(2, &[], &["--closed", "--browser"]);
    project
        .run(&form(&base, &["--width", "1"]))?
        .says(2, &[], &["--width number 1"]);
    project.run(&form(&base, &[]))?.says(0, &[], &[]);
    Ok(())
}

#[test]
fn the_pinned_browser_is_used_when_it_is_there_and_never_when_it_is_damaged() -> Tested {
    let project = Project::plain("sa-pin")?;
    let base = project.head()?;
    project.commit(&[("a.html", &styled("changed"))])?;
    let own = project.top.path().join("own");
    for tool in ["tools/bun", "tools/agent-browser"] {
        copy_tree(&data_home()?.join(tool), &own.join("hard-eng").join(tool))?;
    }
    let lock = tools::embedded_lock()?;
    let version = &lock.tools["chrome-headless-shell"].version;
    let pinned = own
        .join("hard-eng/tools/chrome-headless-shell")
        .join(version);
    fs::create_dir_all(&pinned)?;
    fs::write(pinned.join("chrome-headless-shell"), "no browser")?;
    let words = form(&base, &["--closed", "--steps-keep-data"]);
    let mut command = project.screen_in(&project.root, &words)?;
    let out = command.env("XDG_DATA_HOME", &own).output()?;
    let told = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(
        told.contains("hard-eng tools install chrome-headless-shell"),
        "{told}"
    );
    assert!(!project.mark().exists(), "an app was started");
    Ok(())
}

#[test]
fn a_change_that_no_page_uses_starts_no_app() -> Tested {
    let project = Project::plain("sa-doc")?;
    let base = project.head()?;
    let head = project.commit(&[("README.md", "two\n")])?;
    let words = ["--from", &base, "--start", "gone.ts"];
    project
        .run(&words)?
        .says(0, &["no page uses a changed file", &base, &head], &[]);
    project
        .run(&["--from", "nothing", "--start", "gone.ts"])?
        .says(
            1,
            &[],
            &["--from nothing", "Next step: give --from a commit"],
        );
    project
        .run(&[&words[..], &["--app", "web"]].concat())?
        .says(1, &[], &["Next step: give --app the folder of the app"]);
    project.commit(&[("a.html", &styled("new"))])?;
    project
        .run(&words)?
        .says(1, &[], &["app ended by itself", "Next step:"]);
    Ok(())
}

/// #1468
#[test]
fn a_change_of_a_native_screen_alone_asks_for_no_browser_picture() -> Tested {
    let project = Project::plain("sa-nat")?;
    let base = project.head()?;
    project.commit(&[(
        "ios/Row.swift",
        "import SwiftUI\nstruct Row: View { var body: some View { Text(\"b\") } }\n",
    )])?;
    let words = ["--from", &base, "--start", "gone.ts"];
    project.run(&words)?.says(
        0,
        &[
            "ios/Row.swift: a native screen",
            "no page uses a changed file",
        ],
        &[],
    );
    project.commit(&[("a.html", &styled("new"))])?;
    let both = project.run(&words)?;
    both.says(
        1,
        &["ios/Row.swift: a native screen"],
        &["app ended by itself"],
    );
    Ok(())
}

/// #1517 and #1712
#[test]
fn a_change_of_three_pages_with_one_route_measures_all_three_from_the_commit() -> Tested {
    let project = Project::plain("sa-three")?;
    let base = project.head()?;
    let head = project.commit(&[("style.css", ".box { width: 900px }\n")])?;
    let words = form(
        &base,
        &["--setting", "MARK", "--route", "/a.html", "--width", "390"],
    );
    project.write("b.html", &styled("edited and not committed"))?;
    project.run(&words)?.says(
        1,
        &[],
        &[
            "the working tree is not the tree of HEAD",
            "Next step: commit or remove every change",
        ],
    );
    assert!(!project.mark().exists(), "an app was started");
    git(&project.root, &["checkout", "-q", "b.html"])?;
    project.run(&words)?.says(
        1,
        &[
            "added --route /b.html",
            "added --route /c.html",
            &base,
            &head,
        ],
        &[
            "6 screens measured now, 0 taken from the store",
            "new: /c.html at 390 px",
            "too wide",
        ],
    );
    Ok(())
}

/// #1479
#[test]
fn a_new_page_does_not_pay_for_an_old_fault_of_a_part_that_it_shares() -> Tested {
    let project = Project::plain("sa-new")?;
    let wide = "<footer><div style='width:900px;height:20px;background:#ddd'>foot</div></footer>";
    let shared = |body: &str| page("", &format!("{body}</main>{wide}<main hidden>"));
    let base = project.commit(&[("index.html", &shared("home"))])?;
    project.commit(&[("offer.html", &shared("offer"))])?;
    let words = form(&base, &["--setting", "MARK", "--width", "390"]);
    let said = ["added --route /offer.html", "added --route /,"];
    project.run(&words)?.says(0, &said, &[]);
    let own = "<div style='width:800px;height:20px;background:#eee'>own</div>";
    project.commit(&[("offer.html", &shared(own))])?;
    let told = project.run(&words)?;
    told.says(1, &["added --route /,"], &["new: /offer.html at 390 px"]);
    assert!(!told.err.contains("footer"), "{}", told.err);
    Ok(())
}

#[test]
fn an_added_old_page_that_leads_on_to_another_stops_nothing() -> Tested {
    let project = Project::plain("sa-leads")?;
    let leads = page("<script>location.replace('/a.html')</script>", "home");
    let base = project.commit(&[("index.html", &leads)])?;
    project.commit(&[("offer.html", &page("", "offer"))])?;
    let words = form(&base, &["--setting", "MARK", "--width", "390"]);
    let left_out = ["left out the added --route /,"];
    project.run(&words)?.says(0, &left_out, &[]);
    let own = "<div style='width:800px;height:20px;background:#eee'>own</div>";
    project.commit(&[("offer.html", &page("", own))])?;
    let told = project.run(&words)?;
    told.says(1, &left_out, &["new: /offer.html at 390 px"]);
    Ok(())
}

/// #1046 and #1516
#[test]
fn a_commit_of_the_same_bytes_takes_no_base_capture_and_another_base_commit_does() -> Tested {
    let project = Project::plain("sa-store")?;
    let first = project.head()?;
    let second = project.commit(&[("b.html", &styled("new"))])?;
    project.commit(&[("README.md", "two\n")])?;
    let browser = project.browser()?;
    let kept = ["--closed", "--browser", &browser, "--route", "/b.html"];
    let started = Instant::now();
    project.run(&form(&first, &kept))?.says(
        0,
        &[
            "/b.html at 390 px",
            "/b.html at 768 px",
            "/b.html at 1280 px",
            "6 screens measured now, 0 taken from the store",
        ],
        &[],
    );
    eprintln!("cold run: {:?}", started.elapsed());
    let other = project.top.path().join("other");
    let other_text = hard_eng::git::path_text(&other)?.to_owned();
    git(
        &project.root,
        &["worktree", "add", "-q", "-b", "other", &other_text],
    )?;
    git(
        &other,
        &["commit", "-q", "--allow-empty", "-m", "same bytes"],
    )?;
    let started = Instant::now();
    project.run_in(&other, &form(&first, &kept))?.says(
        0,
        &["0 screens measured now, 6 taken from the store"],
        &[],
    );
    eprintln!("second run, from another worktree: {:?}", started.elapsed());
    let told = project.run(&form(&second, &kept))?;
    told.says(0, &["3 screens measured now, 3 taken from the store"], &[]);
    // A capture of the base in the place of one of the head would show the old page here.
    let same = "looks different from the base: /b.html";
    assert!(!told.out.contains(same), "{}", told.out);
    Ok(())
}

/// #1756 and #1763
#[test]
fn a_pattern_page_with_no_address_is_refused_and_the_printed_step_followed_passes() -> Tested {
    let project = Project::new(
        "sa-pat",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            (
                "web/package.json",
                "{\"name\":\"web\",\"dependencies\":{\"next\":\"16.0.0\"}}\n",
            ),
            ("web/server.ts", POSTS),
            (
                "web/app/posts/[id]/page.tsx",
                "export default \"<main>one</main>\";\n",
            ),
            ("notes.txt", "one\n"),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[(
        "web/app/posts/[id]/page.tsx",
        "export default \"<main>two</main>\";\n",
    )])?;
    let words = form(
        &base,
        &["--app", "web", "--setting", "MARK", "--width", "390"],
    );
    project.write("notes.txt", "two\n")?;
    project.run(&words)?.says(
        1,
        &[],
        &[
            "the working tree is not the tree of HEAD",
            "/posts/[id]",
            "web/app/posts/[id]/page.tsx",
            "commit or remove every change, then run the same command again with these words added: --route /posts/1",
        ],
    );
    git(&project.root, &["checkout", "-q", "notes.txt"])?;
    let beside = [&words[..], &["--route", "/posts"]].concat();
    project.run(&beside)?.says(1, &[], &["/posts/[id]"]);
    let refused = project.run(&words)?;
    refused.says(1, &[], &["/posts/[id]", "web/app/posts/[id]/page.tsx"]);
    assert!(!project.mark().exists(), "an app was started");
    let added = refused.added()?;
    let followed: Vec<&str> = words
        .iter()
        .copied()
        .chain(added.iter().map(String::as_str))
        .collect();
    project
        .run(&followed)?
        .says(0, &["2 screens measured now"], &[]);
    Ok(())
}

#[test]
fn pages_that_cannot_be_named_need_a_route_and_the_answer_says_what_is_not_proved() -> Tested {
    let project = Project::new(
        "sa-all",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            (
                "web/package.json",
                "{\"name\":\"web\",\"dependencies\":{\"vue-router\":\"4.0.0\"}}\n",
            ),
            ("web/server.ts", SERVER),
            ("web/index.html", &page("", "home")),
            ("web/src/view.ts", "export const view = 1;\n"),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[("web/src/view.ts", "export const view = 2;\n")])?;
    let words = form(&base, &["--app", "web", "--width", "390"]);
    let refused = project.run(&words)?;
    refused.says(1, &[], &["does not read the pages of vue-router"]);
    let added = refused.added()?;
    let followed: Vec<&str> = words
        .iter()
        .copied()
        .chain(added.iter().map(String::as_str))
        .collect();
    project.run(&followed)?.says(
        0,
        &["not proved", "vue-router", "2 screens measured now"],
        &[],
    );
    Ok(())
}

/// A shell wider than a phone shows only on the pages inside it, so a changed one needs a page inside it named.
#[test]
fn a_changed_layout_of_pages_that_cannot_be_named_needs_a_page_inside_it() -> Tested {
    let project = Project::new(
        "sa-wrap",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            (
                "web/package.json",
                "{\"name\":\"web\",\"dependencies\":{\"vue-router\":\"4.0.0\"}}\n",
            ),
            ("web/server.ts", SERVER),
            ("web/index.html", &page("", "home")),
            ("web/inside.html", &page("", "inside")),
            (
                "web/src/shell.ts",
                "export const shell = '<RouterView />';\n",
            ),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[(
        "web/src/Shell.vue",
        "<template><main><RouterView /></main></template>\n",
    )])?;
    let bare = form(&base, &["--app", "web", "--width", "390"]);
    project.run(&bare)?.says(
        1,
        &[],
        &[
            "Next step: add --route /",
            "add a --route of a page that web/src/Shell.vue wraps",
        ],
    );
    let words = form(&base, &["--app", "web", "--width", "390", "--route", "/"]);
    project.run(&words)?.says(
        1,
        &[],
        &[
            "web/src/Shell.vue wraps other pages",
            "add a --route of a page that web/src/Shell.vue wraps",
        ],
    );
    let wide = form(&base, &["--app", "web", "--width", "1280", "--route", "/"]);
    let told = project.run(&wide)?;
    told.says(1, &[], &["web/src/Shell.vue wraps other pages"]);
    assert!(!told.err.contains("width of a phone"), "{}", told.err);
    let inside = [&words[..], &["--route", "/inside.html"]].concat();
    project
        .run(&inside)?
        .says(0, &["4 screens measured now"], &[]);
    Ok(())
}

/// Each router shows the page inside a layout by a word of its own.
#[test]
fn a_changed_layout_of_each_router_that_is_not_read_needs_a_page_inside_it() -> Tested {
    for (package, file, outlet) in [
        (
            "@angular/core",
            "web/src/app.component.html",
            "<router-outlet></router-outlet>",
        ),
        ("nuxt", "web/app.vue", "<NuxtPage />"),
        (
            "nuxt",
            "web/app.vue",
            "<NuxtLayout><p>home</p></NuxtLayout>",
        ),
        ("nuxt", "web/layouts/default.vue", "<slot />"),
        ("expo-router", "web/app/_layout.tsx", "<Slot />"),
        ("expo-router", "web/app/_layout.tsx", "<Stack />"),
        (
            "@builder.io/qwik-city",
            "web/src/layout.tsx",
            "<RouterOutlet />",
        ),
        ("ember-source", "web/app/application.hbs", "{{outlet}}"),
        ("vitepress", "web/Layout.vue", "<Content />"),
        ("vuepress", "web/Layout.vue", "<Content />"),
        (
            "preact-router",
            "web/src/shell.tsx",
            "<Router><p /></Router>",
        ),
        (
            "svelte-spa-router",
            "web/src/Shell.svelte",
            "<Router {routes} />",
        ),
        (
            "svelte-routing",
            "web/src/Shell.svelte",
            "<Router url=\"/\" />",
        ),
    ] {
        let manifest =
            format!("{{\"name\":\"web\",\"dependencies\":{{\"{package}\":\"1.0.0\"}}}}\n");
        let project = Project::new(
            "sa-outlet",
            &[
                ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
                ("web/package.json", &manifest),
                ("web/server.ts", SERVER),
                ("web/index.html", &page("", "home")),
            ],
        )?;
        let base = project.head()?;
        project.commit(&[(file, &format!("<div>\n{outlet}\n</div>\n"))])?;
        let words = form(&base, &["--app", "web", "--width", "390", "--route", "/"]);
        let wraps = format!("{file} wraps other pages");
        project.run(&words)?.says(1, &[], &[&wraps]);
    }
    Ok(())
}

#[test]
fn a_page_changed_to_stay_white_over_a_second_is_new() -> Tested {
    let project = Project::new(
        "sa-white",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            ("server.ts", SERVER),
            ("index.html", &page("", "home")),
        ],
    )?;
    let base = project.head()?;
    let held = page("<script src=/late.js></script>", "home");
    project.commit(&[("index.html", &held)])?;
    let browser = project.browser()?;
    let words = form(
        &base,
        &["--route", "/", "--width", "390", "--browser", &browser],
    );
    project
        .run(&words)?
        .says(1, &[], &["/ at 390 px: the page stays white for 1."]);
    Ok(())
}

#[test]
fn a_white_page_is_measured_again_on_the_next_run_and_not_kept() -> Tested {
    let project = Project::new(
        "sa-again",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            ("server.ts", SERVER),
            ("index.html", &page("", "home")),
        ],
    )?;
    let base = project.head()?;
    let held = page("<script src=/late.js></script>", "home");
    project.commit(&[("index.html", &held)])?;
    let browser = project.browser()?;
    let kept = ["--setting", "MARK", "--closed", "--browser", &browser];
    let words = form(
        &base,
        &[&kept[..], &["--route", "/", "--width", "390"]].concat(),
    );
    let white = "/ at 390 px: the page stays white for 1.";
    project.run(&words)?.says(1, &[], &[white]);
    let asked = project.mark().with_extension("late");
    fs::remove_file(&asked)?;
    project
        .run(&words)?
        .says(1, &[], &["0 screens measured now", white]);
    assert!(asked.exists(), "the white page was not loaded again");
    Ok(())
}

#[test]
fn a_page_changed_so_that_its_bar_stands_past_the_screen_is_new() -> Tested {
    let bar = |bottom: i32| {
        let style =
            format!("position:fixed;left:0;right:0;bottom:{bottom}px;height:56px;background:#eee");
        page("", &format!("home<nav style='{style}'>bar</nav>"))
    };
    let project = Project::new(
        "sa-bar",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            ("server.ts", SERVER),
            ("index.html", &bar(0)),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[("index.html", &bar(-7))])?;
    let words = form(&base, &["--route", "/", "--width", "390"]);
    project
        .run(&words)?
        .says(1, &[], &["is a bar at the edge of the screen, and 7 px"]);
    Ok(())
}

#[test]
fn a_page_changed_to_ask_for_its_data_five_times_in_a_line_is_told_by_the_program() -> Tested {
    let asks = |steps: &str| {
        page(
            "",
            &format!(
                "<h1>Plots</h1><div id=rows aria-busy=true><p>Loading</p></div><script type=module>let data; for (const step of [{steps}]) data = await (await fetch(`/step-${{step}}.json`)).json(); rows.textContent = data.join(' '); rows.removeAttribute('aria-busy');</script>"
            ),
        )
    };
    let steps: Vec<(String, &str)> = (1..=5)
        .map(|step| (format!("step-{step}.json"), "[\"a\"]"))
        .collect();
    let mut files = vec![
        ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
        ("server.ts", SERVER),
    ];
    files.extend(steps.iter().map(|(name, text)| (name.as_str(), *text)));
    let one = asks("1");
    files.push(("index.html", &one));
    let project = Project::new("sa-line", &files)?;
    let base = project.head()?;
    project.commit(&[("index.html", &asks("1, 2, 3, 4, 5"))])?;
    let words = form(&base, &["--route", "/", "--width", "390"]);
    project.run(&words)?.says(
        1,
        &[],
        &["the page asks for its data more than 3 times in a line"],
    );
    Ok(())
}

#[test]
fn an_app_that_ends_and_a_signal_stop_the_run_and_leave_nothing() -> Tested {
    let project = Project::plain("sa-stop")?;
    let base = project.head()?;
    project.commit(&[("a.html", &styled("new"))])?;
    let ends = form(&base, &["--route", "/end", "--width", "390"]);
    project
        .run(&ends)?
        .says(1, &[], &["app ended by itself", "nothing is judged"]);
    let hangs = form(
        &base,
        &["--setting", "MARK", "--route", "/slow", "--width", "390"],
    );
    let mut child = project
        .screen_in(&project.root, &hangs)?
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(60);
    while fs::read_to_string(project.mark()).ok().as_deref() != Some("slow") {
        assert!(Instant::now() < end, "the page was never opened");
        std::thread::sleep(Duration::from_millis(50));
    }
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()?;
    assert!(sent.success(), "{sent}");
    let ended = child.wait()?;
    assert_eq!(ended.signal(), Some(15), "{ended}");
    #[cfg(target_os = "linux")]
    assert_eq!(
        running_with(project.top.path().to_str().ok_or("no text")?)?,
        Vec::<PathBuf>::new()
    );
    project.nothing_is_left()?;
    Ok(())
}

/// The programs that still run with a text in their settings.
#[cfg(target_os = "linux")]
fn running_with(mark: &str) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let folder = entry?.path();
        // A program can end while the list is read, and one of another user cannot be read.
        let held = fs::read(folder.join("environ")).unwrap_or_default();
        if held.windows(mark.len()).any(|part| part == mark.as_bytes()) {
            found.push(folder);
        }
    }
    Ok(found)
}

#[cfg(target_os = "linux")]
#[test]
fn an_interrupt_between_two_of_many_pages_ends_soon_and_leaves_no_browser() -> Tested {
    let project = Project::plain("sa-many")?;
    let base = project.head()?;
    project.commit(&[("a.html", &styled("new"))])?;
    let widths: Vec<String> = (390..420).map(|width| width.to_string()).collect();
    let mut words = vec!["--setting", "MARK"];
    words.extend(widths.iter().flat_map(|width| ["--width", width.as_str()]));
    let mut child = project
        .screen_in(&project.root, &form(&base, &words))?
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(60);
    while fs::read_to_string(project.mark()).ok().as_deref() != Some("asked") {
        assert!(Instant::now() < end, "no page was opened");
        assert!(child.try_wait()?.is_none(), "the run ended");
        std::thread::sleep(Duration::from_millis(50));
    }
    let start = Instant::now();
    let sent = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()?;
    assert!(sent.success(), "{sent}");
    let ended = child.wait()?;
    let taken = start.elapsed();
    assert_eq!(ended.signal(), Some(2), "{ended}");
    assert_eq!(
        running_with(project.top.path().to_str().ok_or("no text")?)?,
        Vec::<PathBuf>::new(),
        "after {taken:?}"
    );
    assert!(taken < Duration::from_secs(9), "{taken:?}");
    project.nothing_is_left()
}

impl Project {
    fn verify(&self, base: &str, secret: &str) -> Result<Told, Box<dyn Error>> {
        self.verify_in(&self.root, base, secret)
    }

    fn verify_in(&self, root: &Path, base: &str, secret: &str) -> Result<Told, Box<dyn Error>> {
        let out = self
            .program_in(root, &["verify", "--base", base])?
            .env("SHOWN", secret)
            .output()?;
        self.nothing_is_left()?;
        Ok(Told {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn started(&self) -> Result<bool, Box<dyn Error>> {
        let mark = self.mark();
        let is_there = mark.exists();
        if is_there {
            fs::remove_file(mark)?;
        }
        Ok(is_there)
    }
}

const ENTRY: &str = r#"{"schema_version": 1, "screens": {"apps": [{"app": ".", "words": ["--start", "server.ts", "--setting", "MARK", "--setting", "SHOWN", "--width", "390", "--closed"]}]}}"#;

/// #1712: a change of many pages cannot pass the checks with no picture of them.
#[test]
fn verify_compares_each_page_that_a_change_can_alter_and_keeps_only_a_pass() -> Tested {
    let project = Project::plain("sa-job")?;
    git(&project.root, &["rm", "-q", "package.json"])?;
    let silent = project.commit(&[])?;
    project.commit(&[("style.css", ".box { width: 101px }\n")])?;
    let line = "not judged by screens: hard-eng.json has no entry in screens.apps for the app ., 3 pages can show this change, first /a.html because of style.css";
    let unnamed = project.verify(&silent, "a")?;
    unnamed.says(0, &[line], &[]);
    assert!(!project.started()?, "an app was started");

    let base = project.commit(&[("hard-eng.json", ENTRY)])?;
    project.commit(&[("README.md", "two\n")])?;
    let apart = project.verify(&base, "a")?;
    apart.says(0, &[], &[]);
    assert!(!apart.out.contains("screens"), "{}", apart.out);

    project.write("style.css", ".box { width: 900px }\n")?;
    let edited = project.verify(&base, "a")?;
    let step = "screens (not-committed) run hard-eng verify --base";
    edited.says(0, &[step, "after a commit of every change"], &[]);
    assert!(!project.started()?, "an app was started");

    project.commit(&[])?;
    for _ in 0..2 {
        let wide = project.verify(&base, "a")?;
        wide.says(
            1,
            &[],
            &[
                "/c.html at 390 px",
                "too wide",
                "(screens)",
                "1 failed: screens",
            ],
        );
        assert!(project.started()?, "a failure came from the store");
    }

    project.commit(&[
        ("style.css", ".box { width: 101px }\n"),
        ("c.html", &boxed(102)),
    ])?;
    for (secret, starts) in [("a", true), ("a", false), ("b", true)] {
        let passed = project.verify(&base, secret)?;
        passed.says(0, &["1 passed here, 0 failed"], &[]);
        assert_eq!(project.started()?, starts, "{secret}");
    }
    // What an app that is not closed shows can change with no file.
    project.commit(&[("hard-eng.json", &ENTRY.replace(r#", "--closed""#, ""))])?;
    for _ in 0..2 {
        project
            .verify(&base, "a")?
            .says(0, &["1 passed here, 0 failed"], &[]);
        assert!(project.started()?, "a pass of an open app was kept");
    }
    Ok(())
}

#[test]
fn a_push_takes_the_stored_pass_of_the_screens_and_no_other_one() -> Tested {
    let project = Project::plain("sa-push")?;
    git(&project.root, &["rm", "-q", "package.json"])?;
    let base = project.commit(&[("hard-eng.json", ENTRY)])?;
    let origin = project.top.path().join("origin.git");
    let origin = origin.to_str().ok_or("no text")?;
    git(&project.root, &["init", "-q", "--bare", origin])?;
    git(&project.root, &["remote", "add", "origin", origin])?;
    git(
        &project.root,
        &["push", "-q", "origin", "HEAD:refs/heads/main"],
    )?;
    git(&project.root, &["fetch", "-q", "origin"])?;
    git(&project.root, &["remote", "set-head", "origin", "main"])?;
    let pushed = || -> Result<String, Box<dyn Error>> {
        let line = format!(
            "HEAD {} refs/heads/task {}\n",
            project.head()?,
            "0".repeat(40)
        );
        let mut child = project
            .program_in(&project.root, &["push", "origin", origin])?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().ok_or("no input")?;
        std::io::Write::write_all(&mut input, line.as_bytes())?;
        drop(input);
        let out = child.wait_with_output()?;
        Ok(String::from_utf8([out.stdout, out.stderr].concat())?)
    };

    project.commit(&[("c.html", &boxed(900))])?;
    let told = pushed()?;
    assert!(told.contains("screens (no-record)"), "{told}");
    project
        .verify(&base, "a")?
        .says(1, &[], &["1 failed: screens"]);
    let told = pushed()?;
    assert!(told.contains("1 failed: screens"), "{told}");
    project.commit(&[("c.html", &boxed(102))])?;
    project
        .verify(&base, "a")?
        .says(0, &["1 passed here, 0 failed"], &[]);
    let told = pushed()?;
    assert!(
        told.contains("1 passed here, 0 failed") && !told.contains("screens ("),
        "{told}"
    );
    Ok(())
}

fn one_app(app: &str, start: &str) -> String {
    format!(
        r#"{{"schema_version": 1, "screens": {{"apps": [{{"app": "{app}", "words": ["--start", "{start}", "--setting", "MARK", "--width", "390", "--closed"]}}]}}}}"#
    )
}

impl Project {
    fn told(&self, words: &[&str], input: &str) -> Result<String, Box<dyn Error>> {
        let mut child = self
            .program_in(&self.root, words)?
            .env("CLAUDE_CODE_SESSION_ID", "s1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        std::io::Write::write_all(&mut stdin, input.as_bytes())?;
        drop(stdin);
        let out = child.wait_with_output()?;
        let text = String::from_utf8([out.stdout, out.stderr].concat())?;
        assert!(out.status.success(), "{text}");
        Ok(text)
    }

    /// Asks the question of a record and gives its id.
    fn asks(&self, record: &str) -> Result<String, Box<dyn Error>> {
        let told = self.told(&["ask"], record)?;
        let (_, id) = told.split_once("(question ").ok_or("no question")?;
        Ok(id.split_once(')').ok_or("no id")?.0.to_owned())
    }

    /// The person writes a message.
    fn answers(&self, answer: &str) -> Tested {
        let event = serde_json::json!({
            "session_id": "s1", "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
            "transcript_path": self.root.join("none.jsonl"), "cwd": self.root,
            "permission_mode": "default", "hook_event_name": "UserPromptSubmit", "prompt": answer,
        });
        let said = self.told(&["hook"], &event.to_string())?;
        assert!(said.contains("stored the answer"), "{answer}: {said}");
        Ok(())
    }
}

/// #1475: the job says what `screen` left open, and a pass that rests on a yes ends with the yes.
#[test]
fn a_pass_with_a_yes_is_asked_again_and_a_bare_new_page_is_told() -> Tested {
    let site = |footer: &str| {
        page(
            "<header><p>home</p></header><nav><p>menu</p></nav>",
            &format!("a</main>{footer}"),
        )
    };
    let whole = site("<footer><p>terms</p></footer>");
    let entry = one_app(".", "server.ts");
    let project = Project::new(
        "sa-frame",
        &[
            ("hard-eng.json", &entry),
            ("server.ts", SERVER),
            ("index.html", &whole),
            ("jobs.html", &whole),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[("team.html", &page("", "team"))])?;
    let line = "not judged by screens: whether the new page /team.html lacks the shared header, navigation or footer";
    for _ in 0..2 {
        project.verify(&base, "a")?.says(0, &[line], &[]);
    }

    let base = project.head()?;
    project.commit(&[("jobs.html", &site(""))])?;
    project.started()?;
    let lost = project.verify(&base, "a")?;
    lost.says(1, &[], &["the footer is gone"]);
    let tree = git(&project.root, &["rev-parse", "HEAD^{tree}"])?;
    let records = data()?.join("hard-eng/records").join(tree);
    let told = fs::read_to_string(records.join("screens.txt"))?;
    let (_, record) = told.split_once("<<'ASK'\n").ok_or("no question")?;
    let (record, _) = record.split_once("\nASK").ok_or("no end")?;
    let id = project.asks(record)?;
    project.answers("yes")?;
    project
        .verify(&base, "a")?
        .says(0, &["1 passed here, 0 failed"], &[]);
    project.answers(&format!("{id} 2"))?;
    project
        .verify(&base, "a")?
        .says(1, &[], &["the person said no"]);
    git(&project.root, &["checkout", "-q", "-b", "other"])?;
    let other = project.verify(&base, "a")?;
    other.says(1, &[], &["the footer is gone"]);
    assert!(!other.err.contains("the person said no"), "{}", other.err);
    Ok(())
}

const BOX: &str = "<div class=box>c</div>";

#[test]
fn a_pass_of_one_project_is_none_for_another_in_the_same_repository() -> Tested {
    let entry = one_app(".", "server.ts");
    let page = styled(BOX);
    let sheet = |width: u32| format!(".box {{ width: {width}px }}\n");
    let mut files = Vec::new();
    for file in [
        ("hard-eng.json", entry.as_str()),
        ("server.ts", SERVER),
        ("index.html", &page),
        ("style.css", &sheet(100)),
    ] {
        for folder in ["x", "y"] {
            files.push((format!("{folder}/{}", file.0), file.1.to_owned()));
        }
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let project = Project::new("sa-two", &files)?;
    let base = project.head()?;
    let [x, y] = ["x", "y"].map(|name| project.root.join(name));
    let wide = |told: &Told| told.says(1, &[], &["too wide", "1 failed: screens"]);

    project.commit(&[("x/note.md", "a\n"), ("y/style.css", &sheet(900))])?;
    project.verify_in(&x, &base, "a")?.says(0, &[], &[]);
    wide(&project.verify_in(&y, &base, "a")?);
    project.commit(&[("x/style.css", &sheet(101))])?;
    let passed = project.verify_in(&x, &base, "a")?;
    passed.says(0, &["1 passed here, 0 failed"], &[]);
    wide(&project.verify_in(&y, &base, "a")?);
    Ok(())
}

/// Each part of the key that a stored pass has.
#[test]
fn a_pass_counts_for_its_files_its_base_and_its_entry_only() -> Tested {
    let project = Project::plain("sa-key")?;
    fs::create_dir(project.root.join("node_modules"))?;
    let entry = one_app(".", "server.ts");
    let first = project.commit(&[(".gitignore", "node_modules\n"), ("hard-eng.json", &entry)])?;
    let second = project.commit(&[("README.md", "two\n")])?;
    let key = |base: &str| -> Result<String, Box<dyn Error>> {
        let options = verify::Options {
            root: project.root.clone(),
            base: base.to_owned(),
            records: project.top.path().join("records"),
            tools: verify::Tools {
                bun: PathBuf::from("bun").into(),
                store: None,
                is_turn_end: false,
            },
        };
        let mut keys = verify::keys(&options, &verify::Reports::new())?;
        Ok(keys.jobs.remove("screens").ok_or("no such job")??)
    };
    project.commit(&[("style.css", ".box { width: 101px }\n")])?;
    let mut all = vec![key(&second)?, key(&first)?];
    assert_eq!(key(&second)?, all[0]);
    project.commit(&[("style.css", ".box { width: 102px }\n")])?;
    all.push(key(&second)?);
    project.commit(&[("hard-eng.json", &entry.replace("390", "391"))])?;
    all.push(key(&second)?);
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
    Ok(())
}

/// #1438: a pass over a page whose data fails in both apps says that the picture can be the error view.
#[test]
fn a_pass_with_a_page_whose_data_fails_is_told_by_verify() -> Tested {
    let loads = |address: &str, text: &str| {
        page(
            "",
            &format!("{text}<script>fetch('{address}').then(() => {{}})</script>"),
        )
    };
    let files = |text: &str| {
        [
            ("index.html", loads("/index.html", text)),
            ("jobs.html", loads("/none", text)),
            ("news.html", loads("/none", text)),
            ("team.html", loads("/none", text)),
            ("terms.html", loads("/none", text)),
        ]
    };
    let entry = one_app(".", "server.ts");
    let before = files("a");
    let mut first = vec![("hard-eng.json", entry.as_str()), ("server.ts", SERVER)];
    first.extend(before.iter().map(|(path, text)| (*path, text.as_str())));
    let project = Project::new("sa-data", &first)?;
    let base = project.head()?;
    let after = files("b");
    let after: Vec<(&str, &str)> = after
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    project.commit(&after)?;
    let line = "not judged by screens: /jobs.html at 390 px, /news.html at 390 px, /team.html at 390 px and 1 more screen: a request for data fails in both apps, so this can be the error view. Give the route a --see with an element of the full view";
    for _ in 0..2 {
        let told = project.verify(&base, "a")?;
        told.says(0, &[line], &[]);
        assert!(!told.out.contains("/index.html at"), "{}", told.out);
    }
    Ok(())
}

#[test]
fn a_commit_in_the_middle_of_the_job_gives_no_pass() -> Tested {
    let slow = SERVER.replace("if (mark) await", "await Bun.sleep(1500);\nif (mark) await");
    let entry = one_app("a", "server.ts").replace(
        "}]}}",
        r#"}, {"app": "b", "words": ["--start", "server.ts", "--width", "390"]}]}}"#,
    );
    let page = styled(BOX);
    let sheet = ".box { width: 100px }\n";
    let project = Project::new(
        "sa-move",
        &[
            ("hard-eng.json", &entry),
            ("a/server.ts", &slow),
            ("a/index.html", &page),
            ("a/style.css", sheet),
            ("b/server.ts", SERVER),
            ("b/index.html", &page),
            ("b/style.css", sheet),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[
        ("a/style.css", ".box { width: 101px }\n"),
        ("b/style.css", ".box { width: 900px }\n"),
    ])?;
    let child = project
        .program_in(&project.root, &["verify", "--base", &base])?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(60);
    while !project.mark().exists() {
        assert!(Instant::now() < end, "no app was started");
        std::thread::sleep(Duration::from_millis(20));
    }
    project.commit(&[("b/style.css", ".box { width: 102px }\n")])?;
    let out = child.wait_with_output()?;
    let text = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("HEAD moved while the job ran"), "{text}");
    Ok(())
}

#[test]
fn a_new_app_and_a_renamed_start_file_can_pass_with_their_entry() -> Tested {
    let project = Project::new("sa-new", &[("README.md", "one\n")])?;
    let base = project.head()?;
    let page = styled(BOX);
    let web = |start: &'static str, width: u32| {
        [
            ("hard-eng.json".to_owned(), one_app("web", start)),
            (format!("web/{start}"), SERVER.to_owned()),
            ("web/index.html".to_owned(), page.clone()),
            (
                "web/style.css".to_owned(),
                format!(".box {{ width: {width}px }}\n"),
            ),
        ]
    };
    let commit = |start, width| {
        let files = web(start, width);
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        project.commit(&files)
    };
    commit("server.ts", 900)?;
    project
        .verify(&base, "a")?
        .says(1, &[], &["too wide", "1 failed: screens"]);
    let landed = commit("server.ts", 100)?;
    let passed = project.verify(&base, "a")?;
    passed.says(0, &["1 passed here, 0 failed"], &[]);

    git(&project.root, &["rm", "-q", "web/server.ts"])?;
    commit("main.ts", 100)?;
    let passed = project.verify(&landed, "a")?;
    passed.says(0, &["1 passed here, 0 failed"], &[]);
    commit("gone.ts", 100)?;
    git(&project.root, &["rm", "-q", "web/gone.ts"])?;
    project.commit(&[])?;
    project
        .verify(&landed, "a")?
        .says(1, &[], &["the head app ended by itself"]);
    Ok(())
}

/// #1712: no web app passes in silence, wherever it lies and also when its pages cannot be named.
#[test]
fn a_changed_app_with_no_entry_gets_a_line_and_never_a_failure() -> Tested {
    let project = Project::new(
        "sa-line",
        &[
            (
                "nuxt/package.json",
                r#"{"dependencies": {"nuxt": "4.0.0"}}"#,
            ),
            ("nuxt/app.css", "a {}\n"),
            (
                "next/package.json",
                r#"{"dependencies": {"next": "16.0.0"}}"#,
            ),
            (
                "next/next.config.js",
                "module.exports = { basePath: '/x' };\n",
            ),
            ("next/app/page.tsx", "export default 1;\n"),
            ("docs/index.html", &styled("a")),
            ("docs/old.html", "a\n"),
            ("docs/style.css", "a {}\n"),
            ("tool/package.json", "{}"),
            ("tool/a.ts", "export {};\n"),
            (".gitattributes", "*.big filter=big\n"),
            ("a.big", "a\n"),
        ],
    )?;
    let base = project.head()?;
    git(&project.root, &["config", "filter.big.clean", "cat"])?;
    git(&project.root, &["config", "filter.big.smudge", "false"])?;
    git(&project.root, &["config", "filter.big.required", "true"])?;
    git(&project.root, &["rm", "-q", "docs/old.html"])?;
    project.commit(&[
        ("nuxt/app.css", "b {}\n"),
        ("next/app/page.tsx", "export default 2;\n"),
        ("docs/style.css", "b {}\n"),
        ("tool/a.ts", "export { };\n"),
    ])?;
    let told = project.verify(&base, "a")?;
    let none = "not judged by screens: hard-eng.json has no entry in screens.apps for the app";
    told.says(
        0,
        &[
            &format!("{none} nuxt, and its pages cannot be named: the program does not read the pages of nuxt"),
            &format!("{none} next, and its pages cannot be named: next/next.config.js sets basePath"),
            &format!("{none} docs, 1 page can show this change, first / because of docs/style.css"),
        ],
        &[],
    );
    assert!(!told.out.contains("app tool"), "{}", told.out);
    Ok(())
}

/// A changed screen of a web app stops one time, with the entry to add. After that the entry decides.
#[test]
fn a_changed_screen_of_an_app_with_no_entry_stops_until_the_printed_entry_or_a_reason_is_there()
-> Tested {
    let named = "<link rel=stylesheet href=style.css><img alt=x src=pic.svg>";
    let picture = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>\n";
    let project = Project::new(
        "sa-stop",
        &[
            (
                "web/package.json",
                "{\"name\":\"web\",\"private\":true,\"scripts\":{\"start\":\"bun server.ts\"}}\n",
            ),
            ("web/server.ts", SERVER),
            ("web/index.html", &page(named, "home")),
            ("web/style.css", ".box { width: 100px }\n"),
            ("web/pic.svg", picture),
            ("web/tests/index.html", &page("", "test")),
            ("web/README.md", "one\n"),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[
        ("web/README.md", "two\n"),
        ("web/pic.svg", &picture.replace('9', "8")),
        ("web/tests/index.html", &page("", "other test")),
    ])?;
    let still = project.verify(&base, "a")?;
    still.says(0, &["has no entry in screens.apps for the app web, 1 page can show this change, first / because of web/pic.svg"], &[]);

    project.commit(&[("web/style.css", ".box { width: 101px }\n")])?;
    let stopped = project.verify(&base, "a")?;
    let what = "web/style.css changes a screen of the app web, and no entry of hard-eng.json starts this app";
    let sign_in = "One with a sign-in starts with test data and gets more words, before the first";
    stopped.says(1, &[], &[what, sign_in, "1 failed: screens"]);
    let entry = stopped
        .err
        .split_once("verify again: ")
        .and_then(|(_, rest)| rest.split_once(" An app that"))
        .ok_or_else(|| format!("no entry in {}\n{}", stopped.out, stopped.err))?
        .0;
    assert_eq!(
        entry,
        r#"{"app":"web","words":["--start","bun run start"]}"#
    );

    let settings =
        |entry: &str| format!(r#"{{"schema_version": 1, "screens": {{"apps": [{entry}]}}}}"#);
    project.commit(&[("hard-eng.json", &settings(entry))])?;
    let passed = project.verify(&base, "a")?;
    passed.says(0, &[], &[]);
    let lines: Vec<&str> = passed.out.lines().collect();
    let apart = |line: &&&str| line.contains("no entry") && !line.contains("web/tests");
    assert_eq!(lines.iter().find(apart), None);

    let none = |reason: &str| settings(&format!(r#"{{"app": "web", "none": "{reason}"}}"#));
    project.commit(&[("hard-eng.json", &none("it needs a private server"))])?;
    let open = "not judged by screens: the entry of the app web in screens.apps turns the check off: it needs a private server";
    project.verify(&base, "a")?.says(0, &[open], &[]);
    project.write("hard-eng.json", &none("no"))?;
    project
        .verify(&base, "a")?
        .says(1, &[], &["needs a reason of three words or more in none"]);
    Ok(())
}

#[test]
fn the_printed_entry_starts_each_kind_of_app_in_its_own_way_and_a_story_or_a_phone_app_gets_none()
-> Tested {
    let next = |config: &str| {
        (
            r#"{"dependencies": {"next": "16.0.0"}, "scripts": {"build": "next build"}}"#,
            config.to_owned(),
        )
    };
    let (manifest, export) = next("export default { output: \"export\" };\n");
    let (_, plain) = next("export default {};\n");
    let view = "import \"./a.css\";\nexport default 1;\n";
    let router = r#"{"dependencies": {"@react-router/dev": "7.0.0", "vite": "7.0.0"}, "scripts": {"start": "react-router-serve build/server/index.js"}}"#;
    let phone = r#"{"dependencies": {"expo": "54.0.0"}, "scripts": {"start": "expo start"}}"#;
    let project = Project::new(
        "sa-kinds",
        &[
            ("still/package.json", manifest),
            ("still/next.config.mjs", &export),
            ("still/app/page.tsx", view),
            ("still/app/a.css", "a {}\n"),
            ("live/package.json", manifest),
            ("live/next.config.mjs", &plain),
            ("live/app/page.tsx", view),
            ("live/app/a.css", "a {}\n"),
            ("router/package.json", router),
            ("router/app/a.css", "a {}\n"),
            ("phone/package.json", phone),
            ("phone/a.css", "a {}\n"),
            ("told/package.json", router),
            ("told/a.stories.css", "a {}\n"),
            ("told/tests/a.css", "a {}\n"),
        ],
    )?;
    let base = project.head()?;
    let new = "b {}\n";
    project.commit(&[
        ("still/app/a.css", new),
        ("live/app/a.css", new),
        ("router/app/a.css", new),
        ("phone/a.css", new),
        ("told/a.stories.css", new),
        ("told/tests/a.css", new),
    ])?;
    let told = project.verify(&base, "a")?;
    let line = "not judged by screens: hard-eng.json has no entry in screens.apps for the app";
    told.says(
        1,
        &[],
        &[
            r#"{"app":"still","words":["--start","next dev --port {port}"]}"#,
            r#"{"app":"live","words":["--build","bun run build","--start","next start --port {port}"]}"#,
            r#"{"app":"router","words":["--start","bun run start","--route","/"]}"#,
            &format!("{line} phone, "),
            &format!("{line} told, "),
        ],
    );
    assert!(!told.err.contains("changes a screen of the app phone"));
    assert!(!told.err.contains("changes a screen of the app told"));
    Ok(())
}

#[test]
fn a_changed_screen_of_a_native_app_is_named_as_seen_by_no_check() -> Tested {
    let row = |text: &str| {
        format!(
            "import SwiftUI\nstruct Row: View {{ var body: some View {{ Text(\"{text}\") }} }}\n"
        )
    };
    let project = Project::new("sa-native", &[("ios/Row.swift", &row("a"))])?;
    let base = project.head()?;
    project.commit(&[("ios/Row.swift", &row("b"))])?;
    let told = project.verify(&base, "a")?;
    let line = "not judged by screens: 1 changed screen file of a phone app, first ios/Row.swift: no check looks at them there. Next step: run the changed flow in the real app";
    assert!(told.out.contains(line), "{}\n{}", told.out, told.err);
    Ok(())
}

#[test]
fn a_changed_web_screen_of_a_phone_app_says_what_to_try_in_the_app() -> Tested {
    let project = Project::plain("sa-phone")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    project.commit(&[("a.html", &styled("new"))])?;
    let line = "1 changed screen file of a phone app, first a.html: no check looks at them there";
    let told = project.verify(&base, "a")?;
    assert!(!told.out.contains(line), "{}\n{}", told.out, told.err);
    let config = (
        "capacitor.config.json",
        "{\"appId\": \"com.example.app\"}\n",
    );
    project.commit(&[config])?;
    let told = project.verify(&base, "a")?;
    assert!(told.out.contains(line), "{}\n{}", told.out, told.err);
    // The phone app takes the build of another package.
    project.commit(&[
        ("mobile/package.json", "{\"name\": \"mobile\"}\n"),
        (
            "capacitor.config.ts",
            "export default { appId: 'com.example.app', webDir: 'mobile/dist' };\n",
        ),
        ("capacitor.config.json", "{\"webDir\": \"mobile/dist\"}\n"),
    ])?;
    let told = project.verify(&base, "a")?;
    assert!(!told.out.contains(line), "{}\n{}", told.out, told.err);
    Ok(())
}

#[test]
fn an_app_that_does_not_start_or_a_wrong_entry_is_no_pass() -> Tested {
    let project = Project::plain("sa-bad")?;
    git(&project.root, &["rm", "-q", "package.json"])?;
    let entry = |app: &str, words: &str| {
        format!(
            r#"{{"schema_version": 1, "screens": {{"apps": [{{"app": "{app}", "words": [{words}]}}]}}}}"#
        )
    };
    let base = project.commit(&[("hard-eng.json", &entry(".", r#""--start", "gone.ts""#))])?;
    project.commit(&[("a.html", &styled("new"))])?;
    project.verify(&base, "a")?.says(
        1,
        &[],
        &[
            "screens: the result cannot be trusted: .: hard-eng: the ",
            "app ended by itself",
            "Next step:",
            "1 failed: screens",
        ],
    );
    let start = r#""--start", "server.ts""#;
    for (app, words, told) in [
        (".", r#""--route", "/""#, "needs --start"),
        (
            ".",
            r#""--start", "server.ts", "--from", "x""#,
            "holds --from",
        ),
        ("../x", start, "needs an app folder inside"),
        ("web", start, "correct the entry web of screens.apps"),
    ] {
        project.write("hard-eng.json", &entry(app, words))?;
        project.verify(&base, "a")?.says(1, &[], &[told]);
    }
    Ok(())
}

/// The way through `verify` of a project with packages is another one, and `stage` compares its key with the record.
#[test]
fn verify_of_a_package_compares_its_pages_too() -> Tested {
    let project = Project::plain("sa-pack")?;
    fs::create_dir(project.root.join("node_modules"))?;
    let base = project.commit(&[(".gitignore", "node_modules\n"), ("hard-eng.json", ENTRY)])?;
    project.commit(&[("c.html", &boxed(900))])?;
    project.verify(&base, "a")?.says(
        1,
        &[],
        &["/c.html at 390 px", "too wide", "1 failed: screens"],
    );
    project.commit(&[("c.html", &boxed(102))])?;
    let passed = project.verify(&base, "a")?;
    passed.says(0, &["1 passed here, 0 failed"], &[]);
    let tree = git(&project.root, &["rev-parse", "HEAD^{tree}"])?;
    let record = data()?
        .join("hard-eng/records")
        .join(tree)
        .join("screens.json");
    let record = Record::from_json(&fs::read_to_string(record)?)?;
    let options = verify::Options {
        root: project.root.clone(),
        base,
        records: project.top.path().join("records"),
        tools: verify::Tools {
            bun: PathBuf::from("bun").into(),
            store: None,
            is_turn_end: false,
        },
    };
    let keys = verify::keys(&options, &verify::Reports::new())?;
    assert_eq!(keys.jobs.get("screens"), Some(&Ok(record.inputs)));
    Ok(())
}

/// A test that ends only after `server.ts` has started, and then does `after`.
fn waits_for_the_app(project: &Project, after: &str) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        r#"import {{ expect, test }} from "bun:test";
import {{ existsSync, writeFileSync }} from "node:fs";
test("the app runs beside this test", async () => {{
  const end = Date.now() + 60_000;
  while (!existsSync({mark:?}) && Date.now() < end) await Bun.sleep(20);
  expect(existsSync({mark:?})).toBe(true);
  {after}
}}, 90_000);
"#,
        mark = hard_eng::git::path_text(&project.mark())?
    ))
}

#[test]
fn the_pages_are_compared_while_the_tests_run() -> Tested {
    let project = Project::plain("sa-by")?;
    fs::create_dir(project.root.join("node_modules"))?;
    let base = project.commit(&[(".gitignore", "node_modules\n"), ("hard-eng.json", ENTRY)])?;
    let test = waits_for_the_app(&project, "")?;
    project.commit(&[
        ("beside.test.ts", &test),
        ("style.css", ".box { width: 102px }\n"),
    ])?;
    // No test loads the start file, which is no part of this question.
    let done = project.verify(&base, "a")?;
    done.says(1, &[], &["2 passed here, 1 failed: test-rules"]);
    Ok(())
}

/// Such an app can read a database that the tests empty and fill.
#[test]
fn an_app_that_is_not_closed_starts_after_the_tests() -> Tested {
    let project = Project::plain("sa-open")?;
    fs::create_dir(project.root.join("node_modules"))?;
    let entry = ENTRY.replace(r#", "--closed""#, "");
    let base = project.commit(&[(".gitignore", "node_modules\n"), ("hard-eng.json", &entry)])?;
    let test = format!(
        r#"import {{ expect, test }} from "bun:test";
import {{ existsSync }} from "node:fs";
test("no app runs yet", async () => {{
  await Bun.sleep(3000);
  expect(existsSync({:?})).toBe(false);
}});
"#,
        hard_eng::git::path_text(&project.mark())?
    );
    project.commit(&[
        ("beside.test.ts", &test),
        ("style.css", ".box { width: 102px }\n"),
    ])?;
    let done = project.verify(&base, "a")?;
    done.says(1, &[], &["2 passed here, 1 failed: test-rules"]);
    assert!(project.started()?, "the pages were not compared");
    Ok(())
}

/// The answer of the pages would count for nothing, so nobody waits for it.
#[cfg(target_os = "linux")]
#[test]
fn a_run_that_is_refused_stops_the_apps_and_leaves_nothing() -> Tested {
    let project = Project::plain("sa-ref")?;
    fs::create_dir(project.root.join("node_modules"))?;
    let base = project.commit(&[(".gitignore", "node_modules\n"), ("hard-eng.json", ENTRY)])?;
    let test = waits_for_the_app(&project, "writeFileSync(\"README.md\", \"other\\n\");")?;
    project.commit(&[
        ("beside.test.ts", &test),
        ("style.css", ".box { width: 900px }\n"),
    ])?;
    let refused = project.verify(&base, "a")?;
    refused.says(1, &[], &["README.md"]);
    assert!(!refused.err.contains("too wide"), "{}", refused.err);
    let mark = hard_eng::git::path_text(&project.mark())?.to_owned();
    assert_eq!(running_with(&mark)?, Vec::<PathBuf>::new());
    Ok(())
}

/// The start file makes each page, and the project can lie below the top of the repository.
#[test]
fn a_changed_start_file_and_a_change_outside_the_project_folder_are_measured() -> Tested {
    let project = Project::new(
        "sa-below",
        &[
            ("shared/width.ts", "export default 100;\n"),
            ("web/package.json", "{\"name\":\"t\",\"private\":true}\n"),
            ("web/index.html", "<p>a</p>\n"),
            (
                "web/server.ts",
                r#"import width from "../shared/width.ts";
Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.PORT),
  fetch: () => new Response(`<!doctype html><html lang=en><meta name=viewport content="width=device-width"><title>t</title><link rel=icon href=data:,><div style="width:${width}px">a</div>`, { headers: { "content-type": "text/html" } }),
});
"#,
            ),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[("shared/width.ts", "export default 3000;\n")])?;
    let below = project.root.join("web");
    for (folder, more) in [(&project.root, &["--app", "web"][..]), (&below, &[])] {
        let words = [&["--width", "390"], more].concat();
        let told = project.run_in(folder, &form(&base, &words))?;
        told.says(
            1,
            &["added --route /, because of the change of"],
            &["px too wide"],
        );
    }
    let same = project.head()?;
    project
        .run_in(&below, &form(&same, &["--width", "390"]))?
        .says(0, &["there is no change to compare"], &[]);
    Ok(())
}

/// A change of a file beside the folder of the project is no change of the project, but its pages show it.
#[test]
fn verify_below_the_top_compares_a_page_that_uses_a_file_beside_the_project() -> Tested {
    let entry = one_app(".", "server.ts").replace(r#", "--closed""#, "");
    let server = "import { wide } from '../packages/ui/w';\nBun.serve({ hostname: '127.0.0.1', port: Number(process.env.PORT), fetch: () => new Response(`<!doctype html><html lang=en><meta name=viewport content='width=device-width'><title>t</title><link rel=icon href=data:,><main><p style='width:${wide}px'>a</p></main>`, { headers: { 'content-type': 'text/html' } }) });\n";
    let project = Project::new(
        "sa-by",
        &[
            ("web/hard-eng.json", &entry),
            ("web/server.ts", server),
            ("web/index.html", "<p>a</p>"),
            ("packages/ui/w.ts", "export const wide = 100;\n"),
            ("packages/ui/other.ts", "1;\n"),
        ],
    )?;
    let base = project.head()?;
    let web = project.root.join("web");
    project.commit(&[("packages/ui/other.ts", "2;\n")])?;
    let jobs = || -> Result<String, Box<dyn Error>> {
        let out = project
            .program_in(&web, &["jobs", "--base", &base])?
            .output()?;
        assert!(out.status.success(), "{}", out.stderr.escape_ascii());
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    let apart = project.verify_in(&web, &base, "a")?;
    apart.says(0, &["pass, no file changed"], &[]);
    assert_eq!(jobs()?, "{\"jobs\":[]}");
    project.commit(&[("packages/ui/w.ts", "export const wide = 3000;\n")])?;
    assert_eq!(
        jobs()?,
        r#"{"jobs":[{"job":"screens","workflow":".github/workflows/ci.yml"}]}"#
    );
    let wide = project.verify_in(&web, &base, "a")?;
    wide.says(1, &[], &["/ at 390 px", "too wide", "1 failed: screens"]);
    project.commit(&[("packages/ui/w.ts", "export const wide = 101;\n")])?;
    project.verify_in(&web, &base, "a")?.says(
        0,
        &["1 passed here, 0 failed", "one that its pages use"],
        &[],
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_long_run_keeps_no_ended_process_of_its_closed_browsers() -> Tested {
    let project = Project::plain("sa-end")?;
    let base = project.head()?;
    project.commit(&[("a.html", &styled("changed"))])?;
    let mut child = project
        .screen_in(
            &project.root,
            &form(
                &base,
                &["--width", "390", "--width", "600", "--width", "900"],
            ),
        )?
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let own = child.id().to_string();
    let ended = || -> Result<usize, Box<dyn Error>> {
        let all = fs::read_dir("/proc")?.flatten();
        let stats = all.filter_map(|entry| fs::read_to_string(entry.path().join("stat")).ok());
        let is_ended = |stat: &String| {
            let rest = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
            rest.split_whitespace().take(2).eq(["Z", own.as_str()])
        };
        Ok(stats.filter(is_ended).count())
    };
    let mut last = 0;
    while child.try_wait()?.is_none() {
        // What is ended for a whole second is not in the middle of a close.
        let mut least = usize::MAX;
        for _ in 0..10 {
            least = least.min(ended()?);
            std::thread::sleep(Duration::from_millis(100));
        }
        last = last.max(least);
    }
    assert!(child.wait()?.success());
    // Its three browsers leave 16 each. On a slow machine the ones of a browser that closes at this
    // moment stay for more than a second, until its daemon has ended. Two browsers together are a fault.
    assert!(last <= 24, "{last} ended processes stay");
    Ok(())
}

/// #1475: `/` of one app is another page than `/` of the next, so the question names the app.
#[test]
fn a_lost_part_of_one_app_is_asked_for_that_app() -> Tested {
    let framed = page("", "home") + "<footer><p>terms</p></footer>";
    let project = Project::new(
        "sa-two",
        &[
            ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
            ("apps/web/server.ts", SERVER),
            ("apps/web/index.html", &framed),
        ],
    )?;
    let base = project.head()?;
    project.commit(&[("apps/web/index.html", &page("", "home"))])?;
    let more = ["--app", "apps/web", "--route", "/", "--width", "390"];
    let told = project.run(&form(&base, &more))?;
    let asked = "This is the app in the folder apps/web. footer of / at 390 px";
    told.says(1, &[], &["the footer is gone", asked]);
    Ok(())
}

impl Project {
    fn look(&self, base: &str, more: &[&str]) -> Result<Told, Box<dyn Error>> {
        let told = self.command(&[&["look", "--base", base], more].concat())?;
        self.nothing_is_left()?;
        Ok(told)
    }

    fn command(&self, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        let out = self.program_in(&self.root, words)?.output()?;
        Ok(Told {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    /// The reader answers a brief with the rest of its one screen.
    fn reads(
        &self,
        base: &str,
        brief: &Told,
        shows: &str,
        rest: &str,
    ) -> Result<Told, Box<dyn Error>> {
        let (_, mark) = brief
            .out
            .split_once("The mark of this brief is ")
            .ok_or_else(|| format!("no brief in:\n{}\n{}", brief.out, brief.err))?;
        let (mark, _) = mark.split_once('.').ok_or("no mark")?;
        let reply = self.top.path().join("reply.json");
        fs::write(
            &reply,
            format!(r#"{{"look":"{mark}","screens":[{{"screen":1,"shows":"{shows}"{rest}}}]}}"#),
        )?;
        self.look(base, &["--reply", reply.to_str().ok_or("no name")?])
    }
}

/// The files that a line of a brief names.
fn pictures(brief: &Told, line: &str) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let found = brief.out.lines().find_map(|one| one.strip_prefix(line));
    let files = found.ok_or_else(|| format!("no {line:?} in:\n{}", brief.out))?;
    Ok(files.split(' ').map(PathBuf::from).collect())
}

/// Stores a reply to the review of the present commit, with the two marks of its brief.
fn review(project: &Project, base: &str, findings: &str) -> Result<Told, Box<dyn Error>> {
    let brief = project.command(&["review", "--base", base])?;
    let after = |mark: &str, end: char| {
        let (_, rest) = brief.out.split_once(mark)?;
        rest.split_once(end).map(|(word, _)| word.to_owned())
    };
    let diff = after("{\"diff\":\"", '"').ok_or("no diff in the brief")?;
    let end = after("\nEnd mark: ", '\n').ok_or("no end mark in the brief")?;
    let reply = project.top.path().join("review.json");
    let file = after("\nChanged files:\n  ", '\n').ok_or("no changed file in the brief")?;
    let text = format!(
        r#"{{"diff":"{diff}","end":"{end}","findings":{findings},"checked":["{file}:1"]}}"#
    );
    fs::write(&reply, text)?;
    let file = reply.to_str().ok_or("no name")?;
    project.command(&["review", "--base", base, "--reply", file])
}

/// The look comes first, and then the program asks what shows the repair. A fault on a screen has no test here,
/// so a reason answers.
fn repair_told(project: &Project, base: &str) -> Tested {
    let asked = project.command(&["review", "--base", base])?;
    let step = "--case 1 --reason <text>";
    asked.says(
        1,
        &[],
        &["nothing shows yet that the must-fix point 1", step],
    );
    let reason = "The page shows the real total now.";
    project
        .command(&["review", "--base", base, "--case", "1", "--reason", reason])?
        .says(0, &[], &[]);
    Ok(())
}

const WRONG: &str = r#"[{"place":{"file":"a.html"},"kind":"must_fix","claim":"The total is wrong.","trigger":"Open the page.","remedy":"Show the real total."}]"#;

/// #1958: both readers judge the same commit, and one repair answers both.
#[test]
fn the_review_and_the_look_are_both_read_before_the_first_repair() -> Tested {
    let project = Project::plain("sa-both")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let row = |last: &str| {
        let lines: String = (0..25).map(|line| format!("<p>row {line}</p>\n")).collect();
        page(
            "",
            &format!("<p>Your order for the week</p><p>{last}</p>\n{lines}"),
        )
    };
    project.commit(&[("a.html", &row("Save Send Copy Print Share"))])?;
    let look = format!("hard-eng look --base {base}");
    let told = review(&project, &base, WRONG)?;
    told.says(
        1,
        &["hard-eng review: repair", "repair nothing yet", &look],
        &[],
    );

    // The repair comes too early: the screens of this change were never looked at.
    project.commit(&[("a.html", &row("Save Send Copy Print"))])?;
    let early = project.command(&["review", "--base", &base])?;
    early.says(1, &[], &["still need a look", &look]);
    let brief = project.look(&base, &[])?;
    let shows = "Your order for the week";
    let told = project.reads(&base, &brief, shows, CROWDED)?;
    told.says(1, &["hard-eng look: repair"], &[]);
    assert!(!told.out.contains("repair nothing yet"), "{}", told.out);
    repair_told(&project, &base)?;
    let next = project.command(&["review", "--base", &base])?;
    next.says(0, &["Review brief: round 2 of "], &[]);
    Ok(())
}

/// A base is mostly typed as the name of a branch, and the told commands keep that name.
#[test]
fn a_base_that_is_a_branch_name_asks_for_the_look_and_then_lets_the_review_start() -> Tested {
    let project = Project::plain("sa-name")?;
    project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    git(&project.root, &["branch", "trunk"])?;
    project.commit(&[("a.html", &page("", "<p>Your order for the week</p>"))])?;
    let look = "hard-eng look --base trunk";
    let told = review(&project, "trunk", WRONG)?;
    told.says(1, &["repair nothing yet", look], &[]);
    project.commit(&[("a.html", &page("", "<p>Your order for today</p>"))])?;
    let next = || project.command(&["review", "--base", "trunk"]);
    next()?.says(1, &[], &["still need a look", look]);
    project
        .look("trunk", &[])?
        .says(0, &["1 screen of HEAD"], &[]);
    repair_told(&project, "trunk")?;
    next()?.says(0, &["Review brief: round 2 of "], &[]);
    Ok(())
}

#[test]
fn a_look_with_points_names_the_review_that_is_still_owed() -> Tested {
    let project = Project::plain("sa-lf")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let row = |last: &str| {
        let lines: String = (0..25).map(|line| format!("<p>row {line}</p>\n")).collect();
        page(
            "",
            &format!("<p>Your order for the week</p><p>{last}</p>\n{lines}"),
        )
    };
    project.commit(&[("a.html", &row("Save Send Copy Print Share"))])?;
    let brief = project.look(&base, &[])?;
    let shows = "Your order for the week";
    let told = project.reads(&base, &brief, shows, CROWDED)?;
    let step = format!("hard-eng review --base {base}");
    told.says(
        1,
        &["hard-eng look: repair", "repair nothing yet", &step],
        &[],
    );

    project.commit(&[("a.html", &row("Save"))])?;
    project
        .look(&base, &[])?
        .says(1, &[], &["still needs a review", &step]);
    // The brief is printed, so a reader that cannot answer does not lock the look.
    project.command(&["review", "--base", &base])?;
    project
        .look(&base, &[])?
        .says(0, &["1 screen of HEAD"], &[]);
    Ok(())
}

/// A look that this machine cannot take does not lock the review.
#[test]
fn a_look_that_was_tried_and_could_not_be_taken_lets_the_next_review_start() -> Tested {
    let project = Project::plain("sa-tried")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    project.commit(&[("a.html", &page("", "<p>first</p>"))])?;
    review(&project, &base, WRONG)?.says(1, &["repair nothing yet"], &[]);
    project.commit(&[
        ("a.html", &page("", "<p>second</p>")),
        ("server.ts", "throw new Error('no key');\n"),
    ])?;
    project
        .command(&["review", "--base", &base])?
        .says(1, &[], &["still need a look"]);
    project
        .look(&base, &[])?
        .says(1, &[], &["are not ready for a look"]);
    repair_told(&project, &base)?;
    project
        .command(&["review", "--base", &base])?
        .says(0, &["Review brief: round 2 of "], &[]);
    Ok(())
}

const CROWDED: &str = r#","points":[{"rule":"crowded","place":"the row of buttons","claim":"five equal buttons hide the one to press","remedy":"keep Save filled and the others plain"}]"#;

#[test]
fn a_reply_refused_for_the_mark_of_an_older_brief_prints_its_points() -> Tested {
    let project = Project::plain("sa-old")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let row = |last: &str| page("", &format!("<p>Your order for the week</p><p>{last}</p>"));
    project.commit(&[("a.html", &row("Save Send Copy Print Share"))])?;
    let brief = project.look(&base, &[])?;
    brief.says(0, &["Screen 1: /a.html at 390 px"], &[]);
    let shows = "Your order for the week";
    let older = Told {
        code: brief.code,
        out: brief.out.replace("brief is ", "brief is 0"),
        err: String::new(),
    };
    let late = project.reads(&base, &older, shows, CROWDED)?;
    let point = "crowded at the row of buttons: five equal buttons hide the one to press; remedy: keep Save filled and the others plain";
    let kept = format!("screen 1 of the older brief, the page that shows \"{shows}\": {point}");
    late.says(1, &[], &["not the mark of the present brief", &kept]);
    let two = project.top.path().join("two.json");
    fs::write(
        &two,
        format!(
            r#"{{"look":"0","screens":[{{"screen":1,"shows":"Another page"}},{{"screen":2,"shows":"{shows}"{CROWDED}}}]}}"#
        ),
    )?;
    let moved = project.look(&base, &["--reply", two.to_str().ok_or("no name")?])?;
    let kept = format!("screen 2 of the older brief, the page that shows \"{shows}\": {point}");
    moved.says(1, &[], &["not the mark of the present brief", &kept]);
    let stored = project.reads(&base, &brief, shows, CROWDED)?;
    stored.says(1, &["hard-eng look: repair"], &[]);
    Ok(())
}

#[test]
fn a_clean_look_names_a_changed_phone_screen_that_no_browser_shows() -> Tested {
    let project = Project::plain("sa-native")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let native = "import SwiftUI\nstruct Row: View { var body: some View { Text(\"c\") } }\n";
    project.commit(&[("ios/Row.swift", native)])?;
    project.look(&base, &[])?.says(
        0,
        &[
            "hard-eng look: clean",
            "No screen that was compared looks different",
            "Not looked at: 1 changed screen file of a phone app, first ios/Row.swift: no check looks at them there. Next step: run the changed flow",
        ],
        &[],
    );
    Ok(())
}

#[test]
fn a_changed_screen_is_looked_at_one_time_and_a_repair_only_for_what_it_changed() -> Tested {
    let project = Project::plain("sa-look")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    project.commit(&[("README.md", "two\n")])?;
    let none = project.look(&base, &[])?;
    none.says(
        0,
        &[
            "hard-eng look: clean",
            "No screen that was compared looks different",
        ],
        &[],
    );
    assert!(
        !project.started()?,
        "an app was started for a change of no page"
    );

    let row = |last: &str| page("", &format!("<p>Your order for the week</p><p>{last}</p>"));
    project.commit(&[("a.html", &row("Save Send Copy Print Share"))])?;
    let brief = project.look(&base, &[])?;
    brief.says(
        0,
        &[
            "1 screen of HEAD",
            "Screen 1: /a.html at 390 px",
            "3. crowded: ",
        ],
        &[],
    );
    for line in ["  now: ", "  base: "] {
        for file in pictures(&brief, line)? {
            assert_eq!(fs::read(file)?.get(1..4), Some(&b"PNG"[..]));
        }
    }

    // #1917
    let design = project.top.path().join("design.png");
    fs::write(&design, "a picture")?;
    let design = hard_eng::git::path_text(&design)?;
    let approved = project.look(&base, &["--approved", design])?;
    let line = format!("The person approved this design: {design}. What it shows is decided");
    approved.says(0, &["1 screen of HEAD", &line], &[]);
    let none = project.look(&base, &["--approved", "none.png"])?;
    none.says(1, &[], &["--approved none.png is no file"]);

    let unseen = project.reads(&base, &brief, "words that are not there", "")?;
    unseen.says(1, &[], &["\"shows\" of screen 1 must be 4 words or more"]);
    let shows = "Your order for the week";
    let other = CROWDED.replace("crowded", "ugly");
    let unknown = project.reads(&base, &brief, shows, &other)?;
    unknown.says(1, &[], &["\"ugly\" of screen 1 is no rule"]);
    let stored = project.reads(&base, &brief, shows, CROWDED)?;
    let point = "/a.html at 390 px, point 1 (crowded): the row of buttons";
    stored.says(1, &["hard-eng look: repair", point], &[]);
    project.started()?;
    project.look(&base, &[])?.says(1, &[point], &[]);
    assert!(!project.started()?, "the same commit was taken again");

    project.commit(&[("a.html", &row("Save"))])?;
    let second = project.look(&base, &[])?;
    second.says(
        0,
        &[
            "  looked at before: ",
            "changed since that look",
            "open point 1 (crowded)",
        ],
        &[],
    );
    let gone = r#","answers":[{"point":1,"is_gone":true,"seen":"one button is left"}]"#;
    let more = format!("{gone}{CROWDED}");
    let again = project.reads(&base, &second, shows, &more)?;
    again.says(
        1,
        &[],
        &["screen 1 was looked at before, so a new point needs"],
    );
    let silent = project.reads(&base, &second, shows, "")?;
    silent.says(1, &[], &["screen 1 needs one answer to point 1"]);
    let clean = project.reads(&base, &second, shows, gone)?;
    clean.says(0, &["hard-eng look: clean", "The one screen"], &[]);

    // Another commit that leaves the screen as it is asks nobody.
    project.commit(&[("a.html", &format!("{}<!-- same -->", row("Save")))])?;
    project
        .look(&base, &[])?
        .says(0, &["hard-eng look: clean"], &[]);

    // A screen with a fault is not finished, so no reader gets it.
    project.commit(&[("a.html", &row("<img src=/none.png alt=a>"))])?;
    project
        .look(&base, &[])?
        .says(1, &[], &["new: ", "are not ready for a look"]);
    Ok(())
}

/// #2049: another moment of the same page is no new screen, and only a changed file of the page asks again.
#[test]
fn a_clean_look_holds_until_a_file_that_the_page_uses_changes() -> Tested {
    let project = Project::plain("sa-same")?;
    let mood = project.top.path().join("mood.css");
    fs::write(&mood, "p { color: #111 }\n")?;
    let server = SERVER.replace(
        "const file = ",
        &format!(
            "if (path === \"/mood.css\") return new Response(Bun.file({:?}));\n    const file = ",
            hard_eng::git::path_text(&mood)?
        ),
    );
    let base = project.commit(&[
        ("hard-eng.json", &one_app(".", "server.ts")),
        ("server.ts", &server),
    ])?;
    let shows = "Your order for the week";
    let fades = "<style>@keyframes away { to { opacity: 0 } } #old { animation: away 1s forwards }</style>\
                 <link rel=stylesheet href=/mood.css><p id=old>An old message goes</p>";
    let text = |more: &str| page("", &format!("{fades}<p>{shows}</p>{more}"));
    project.commit(&[("a.html", &text(""))])?;
    let brief = project.look(&base, &[])?;
    let told = "hidden at the end of its animation: p \"An old message goes\"";
    brief.says(0, &["1 screen of HEAD", told], &[]);
    project
        .reads(&base, &brief, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);

    fs::write(&mood, "p { color: #222 }\n")?;
    project.commit(&[("a.test.ts", "1;\n")])?;
    let same = project.look(&base, &[])?;
    let kept = "/a.html at 390 px keeps its look";
    same.says(0, &["hard-eng look: clean"], &[kept]);

    // The page changes and shows the same at that moment. The reader did not see the change.
    project.commit(&[("a.html", &text("<!-- one -->"))])?;
    project
        .look(&base, &[])?
        .says(0, &["hard-eng look: clean"], &[]);
    fs::write(&mood, "p { color: #242 }\n")?;
    project.commit(&[("a.test.ts", "2;\n")])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);
    project
        .reads(&base, &asked, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);

    // A server can put a file with an address of its own into this page too.
    fs::write(&mood, "p { color: #252 }\n")?;
    project.commit(&[("b.html", &format!("{}<!-- one -->", styled("b")))])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);
    project
        .reads(&base, &asked, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);

    // A server can read a text by a path that nobody can follow.
    fs::write(&mood, "p { color: #322 }\n")?;
    project.commit(&[("content/home.md", "one\n")])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);
    project
        .reads(&base, &asked, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);

    // No import joins this file to a page, so the page can have changed.
    let route = "export const GET = () => new Response('other');\n";
    fs::write(&mood, "p { color: #333 }\n")?;
    project.commit(&[("app/api/data/route.ts", route)])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);

    project
        .reads(&base, &asked, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);

    // A server can use a script of another page for its data.
    fs::write(&mood, "p { color: #343 }\n")?;
    let uses = "<script type=module src=/lib/orders.ts></script>";
    project.commit(&[
        ("lib/orders.ts", "export const orders = 1;\n"),
        ("b.html", &styled(&format!("b{uses}"))),
    ])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);
    project
        .reads(&base, &asked, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);
    fs::write(&mood, "p { color: #353 }\n")?;
    project.commit(&[("lib/orders.ts", "export const orders = 2;\n")])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);

    project.commit(&[("a.html", &text("<p>more</p>"))])?;
    let other = project.look(&base, &[])?;
    other.says(0, &["  looked at before: "], &[]);
    Ok(())
}

/// Git does not know such a file, so nobody can say that the page is the same.
#[test]
fn a_clean_look_at_an_app_with_data_beside_git_is_asked_again() -> Tested {
    let project = Project::plain("sa-dt")?;
    let server = SERVER.replace(
        "const file = ",
        "if (path === \"/mood.css\") return new Response(Bun.file(\"mood.css\"));\n    const file = ",
    );
    let entry =
        one_app(".", "server.ts").replace(r#""--closed""#, r#""--data", "mood.css", "--closed""#);
    let base = project.commit(&[
        (".gitignore", "mood.css\n"),
        ("hard-eng.json", &entry),
        ("server.ts", &server),
    ])?;
    let mood = project.root.join("mood.css");
    fs::write(&mood, "p { color: #111 }\n")?;
    let shows = "Your order for the week";
    let sheet = "<link rel=stylesheet href=/mood.css>";
    project.commit(&[("a.html", &page("", &format!("{sheet}<p>{shows}</p>")))])?;
    let brief = project.look(&base, &[])?;
    project
        .reads(&base, &brief, shows, "")?
        .says(0, &["hard-eng look: clean"], &[]);
    fs::write(&mood, "p { color: #232 }\n")?;
    project.commit(&[("a.test.ts", "1;\n")])?;
    let asked = project.look(&base, &[])?;
    asked.says(0, &["  looked at before: "], &[]);
    Ok(())
}

#[test]
fn a_wrong_point_is_declined_and_after_three_looks_the_person_is_asked() -> Tested {
    let project = Project::plain("sa-lk3")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let shows = "Your order for the week";
    for turn in 1..=3 {
        project.commit(&[(
            "a.html",
            &page("", &format!("<p>{shows}</p><p>Save {turn}</p>")),
        )])?;
        let brief = project.look(&base, &[])?;
        let rest = if turn == 1 {
            CROWDED.to_owned()
        } else {
            r#","answers":[{"point":1,"is_gone":false,"seen":"the same row"}]"#.to_owned()
        };
        let told = project.reads(&base, &brief, shows, &rest)?;
        told.says(1, &["hard-eng look: repair"], &[]);
        assert_eq!(
            told.out.contains("merge-without-look"),
            turn == 3,
            "{}",
            told.out
        );
    }
    let short = project.look(&base, &["--decline", "1", "--reason", "no"])?;
    short.says(1, &[], &["three words or more"]);
    let reason = "The person chose these buttons on Monday";
    let declined = project.look(&base, &["--decline", "1", "--reason", reason])?;
    declined.says(0, &["hard-eng look: clean"], &[]);
    project.commit(&[("a.html", &page("", &format!("<p>{shows}</p><p>Save</p>")))])?;
    for last in ["Pay", "Send"] {
        project.commit(&[("a.html", &page("", &format!("<p>{shows}</p><p>{last}</p>")))])?;
        let brief = project.look(&base, &[])?;
        brief.says(0, &["declined, do not name it again", reason], &[]);
        let clean = project.reads(&base, &brief, shows, "")?;
        clean.says(0, &["hard-eng look: clean"], &[]);
    }
    Ok(())
}

#[test]
fn the_pictures_show_a_changed_part_inside_a_scroll_area_and_name_it_by_its_words() -> Tested {
    let project = Project::plain("sa-lkv")?;
    let list = |more: &str| {
        let rows = "<p>One row of the long list</p>".repeat(60);
        let area = "<div style='height:300px;overflow:auto'>";
        page(
            "",
            &format!("<h1>Orders</h1>{area}{rows}{more}{rows}</div>"),
        )
    };
    let base = project.commit(&[
        ("hard-eng.json", &one_app(".", "server.ts")),
        ("a.html", &list("")),
    ])?;
    project.commit(&[("a.html", &list("<h2>Late orders</h2>"))])?;
    let brief = project.look(&base, &[])?;
    let named = "changed over the base: h2 \"Late orders\" is new";
    brief.says(0, &[named], &[]);
    assert!(!brief.out.contains("have no picture here"), "{}", brief.out);
    for line in ["  now: ", "  base: "] {
        let files = pictures(&brief, line)?;
        assert_eq!(files.len(), 2, "{line} {files:?}");
        assert_ne!(fs::read(&files[0])?, fs::read(&files[1])?);
    }

    // The request shows the same screen, before and after.
    let body = project.command(&["request", "write", "--base", &base])?;
    assert!(body.out.contains("\n1. /a.html"), "{}", body.out);
    let shown = body.err.split("--attach ").skip(1);
    let files: Vec<&str> = shown
        .filter_map(|one| one.trim_start_matches('\'').split('#').next())
        .collect();
    assert_eq!(files.len(), 2, "{}", body.err);
    assert_ne!(fs::read(files[0])?, fs::read(files[1])?);
    Ok(())
}

#[test]
fn the_brief_names_each_host_that_no_page_reached() -> Tested {
    let project = Project::plain("sa-lkb")?;
    let calls = "<p id=t>Orders come</p><script>fetch('https://api.example.com/orders').catch(() => { t.textContent = 'No connection' })</script>";
    let put = |rest: &str, word: &str| {
        let part = format!("<h1>Orders</h1><p>{word}</p>{rest}");
        project.commit(&[
            ("hard-eng.json", &one_app(".", "server.ts")),
            ("a.html", &page("", &part)),
        ])
    };
    let base = put("", "All of the week")?;
    put("", "All of the month")?;
    let told = "No page reached api.example.com, because the browser blocks calls to it.";
    let brief = project.look(&base, &[])?;
    brief.says(0, &["1 screen of HEAD"], &[]);
    assert!(!brief.out.contains("No page reached"), "{}", brief.out);
    put(calls, "All of the month")?;
    project.look(&base, &[])?.says(0, &[told], &[]);
    Ok(())
}

#[test]
fn a_look_with_no_change_seen_names_a_changed_phone_screen_too() -> Tested {
    let project = Project::plain("sa-nsu")?;
    let put = |scale: &str| {
        let part = format!("<h1 style='transform:scale({scale})'>Orders</h1>");
        project.commit(&[("a.html", &page("", &part))])
    };
    project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let base = put("1")?;
    put("1.000001")?;
    let native = "import SwiftUI\nstruct Row: View { var body: some View { Text(\"c\") } }\n";
    project.commit(&[("ios/Row.swift", native)])?;
    project.look(&base, &[])?.says(
        0,
        &[
            "hard-eng look: no change seen",
            "Not looked at: 1 changed screen file of a phone app, first ios/Row.swift",
        ],
        &[],
    );
    Ok(())
}

#[test]
fn a_screen_whose_pictures_are_the_same_as_at_the_base_gets_no_look() -> Tested {
    let project = Project::plain("sa-lke")?;
    let put = |scale: &str, word: &str| {
        let part = format!("<h1 style='transform:scale({scale})'>Orders</h1>");
        project.commit(&[
            ("a.html", &page("", &part)),
            (
                "b.html",
                &page("", &format!("<h1>People</h1><p>{word}</p>")),
            ),
        ])
    };
    project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let base = put("1", "All of your people")?;
    put("1.000001", "All of your people")?;
    let brief = project.look(&base, &[])?;
    brief.says(0, &["hard-eng look: no change seen", "a.html draws"], &[]);
    // The lower end of a tall part stands in no picture of the size of the window.
    let tall = |colour: &str| {
        let part = format!(
            "<h1>Orders</h1><div style='height:2400px;border-bottom:20px solid {colour}'>Beds</div>"
        );
        let area = format!(
            "<h1>People</h1><div style='height:300px;overflow:auto'><div style='height:900px;border-bottom:20px solid {colour}'>Beds</div></div>"
        );
        project.commit(&[("a.html", &page("", &part)), ("b.html", &page("", &area))])
    };
    let green = tall("green")?;
    tall("red")?;
    let brief = project.look(&green, &[])?;
    brief.says(0, &["2 screens of HEAD", "/a.html", "/b.html"], &[]);
    put("1", "All of your people")?;
    put("1.000001", "Some of your people")?;
    let brief = project.look(&base, &[])?;
    brief.says(0, &["1 screen of HEAD", "/b.html"], &[]);
    assert!(!brief.out.contains("/a.html"), "{}", brief.out);
    Ok(())
}

#[test]
fn a_changed_part_of_a_page_that_no_screen_shows_is_not_called_clean() -> Tested {
    let project = Project::plain("sa-lkn")?;
    project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let behind = |heading: &str| {
        let button = format!(
            "<h1>Welcome</h1><button onclick=\"document.querySelector('main').innerHTML='<h1>{heading}</h1>'\">Enter</button>"
        );
        page("", &button)
    };
    let start = project.commit(&[("a.html", &behind("Inventory"))])?;
    project.commit(&[("a.html", &behind("Removed"))])?;
    let told = project.look(&start, &[])?;
    let said = "hard-eng look: no change seen\na.html draws a part of a page";
    let step = "--state <name> --click <element> --see <element>";
    told.says(0, &[said, step], &[]);
    assert!(!told.out.contains("look: clean"), "{}", told.out);
    project.commit(&[
        ("b.html", &behind("Removed")),
        ("a.html", &behind("Inventory")),
    ])?;
    let start = project.head()?;
    project.commit(&[("a.html", &behind("Gone")), ("b.html", &behind("Gone"))])?;
    let told = project.look(&start, &[])?;
    told.says(0, &["a.html (and 1 more) draws a part"], &[]);
    Ok(())
}

#[test]
fn two_pages_share_a_look_only_when_the_same_change_shows_on_both() -> Tested {
    let project = Project::plain("sa-lks")?;
    let put = |top: &str, a: &str, b: &str| {
        project.commit(&[
            (
                "a.html",
                &page("", &format!("{top}<h1>Orders</h1><p>{a}</p>")),
            ),
            (
                "b.html",
                &page("", &format!("{top}<h1>People</h1><p>{b}</p>")),
            ),
        ])
    };
    project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    let base = put("", "Your order for the week", "All of your people here")?;
    put("", "Your order for the day", "ERR_7 undefined of null")?;
    let brief = project.look(&base, &[])?;
    brief.says(0, &["2 screens of HEAD"], &[]);
    let top = "<header>One new line for all pages</header>";
    put(top, "Your order for the week", "All of your people here")?;
    let brief = project.look(&base, &[])?;
    let shared = "the same change, not shown again: /b.html at 390 px";
    brief.says(0, &["1 screen of HEAD", shared], &[]);
    Ok(())
}

#[test]
fn a_look_where_the_app_cannot_run_names_the_question_for_the_person() -> Tested {
    let project = Project::plain("sa-lkn")?;
    let base = project.commit(&[("hard-eng.json", &one_app(".", "server.ts"))])?;
    project.commit(&[("server.ts", "throw new Error('no key');\n")])?;
    let tree = git(&project.root, &["rev-parse", "HEAD^{tree}"])?;
    let way_on = format!("the act merge-without-look and the scope {tree}");
    project.look(&base, &[])?.says(1, &[], &[&way_on]);
    Ok(())
}

/// #1764: the form that starts both apps reads the ends of the width range too.
#[test]
fn with_no_width_the_form_that_starts_both_apps_resizes_to_the_ends() -> Tested {
    let project = Project::plain("sa-ends")?;
    let base = project.head()?;
    project.commit(&[("c.html", &boxed(350))])?;
    project
        .run(&form(&base, &["--setting", "MARK", "--route", "/c.html"]))?
        .says(1, &[], &["new: /c.html", "after a resize to 320 px"]);
    Ok(())
}
