mod command;
mod review_forms;
mod scratch;
mod sealed;
mod support;
mod walked;

use scratch::scratch;
use sealed::own_git;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const QUESTION: &str = "Can the caller tell this failure from a normal answer? If not, what does the user or operator see during an outage?";
/// The last words of the brief before the list of changed files, when nothing stands between them: the end of the fixed
/// questions of round one.
const BEFORE: &str = " a changed line where you walked it.\n\n";

const ROW: &str = "export async function findInvite(id: string) {
  try {
    const row = await db.getRow({ id });
    return row ? toInvite(row) : null;
  } catch {
    return null;
  }
}
";

struct Lab {
    root: PathBuf,
    top: PathBuf,
}

impl Lab {
    /// `main` with one commit of these files, and the branch `work` at the same place.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let lab = Lab {
            root: top.join("project"),
            top,
        };
        fs::create_dir_all(&lab.root)?;
        lab.git(&["init", "-q", "-b", "main"])?;
        lab.commit(&[("base.txt", "one\n")])?;
        lab.commit(files)?;
        lab.git(&["switch", "-q", "-c", "work"])?;
        Ok(lab)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = own_git(&self.root).args(args).output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn commit(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            write(&self.root, path, text)?;
        }
        self.save()
    }

    fn save(&self) -> Tested {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", "change"])?;
        Ok(())
    }

    fn review(&self, more: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = command::program()?
            .args(["review", "--base", "main"])
            .args(more)
            .env("XDG_DATA_HOME", self.top.join("data"))
            .env("HOME", "/absent/home")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(&self.root)
            .output()?;
        assert!(out.status.success(), "{out:?}");
        assert_eq!(String::from_utf8(out.stderr)?, "");
        Ok(String::from_utf8(out.stdout)?)
    }

    fn brief(&self) -> Result<Brief, Box<dyn Error>> {
        Brief::read(&self.review(&[])?)
    }

    /// Records a round with no finding for HEAD.
    fn read_clean(&self) -> Tested {
        let brief = self.brief()?.text;
        let (_, rest) = brief
            .split_once("With no defect, reply ")
            .ok_or("no form")?;
        let (reply, _) = rest.split_once(". `diff` is").ok_or("no end of the form")?;
        let (_, end) = brief.rsplit_once("\nEnd mark: ").ok_or("no end mark")?;
        let end = end.lines().next().ok_or("no word of the end mark")?;
        let mut reply = reply.replace("<end mark>", end);
        if reply.contains("<file>:<line>") {
            let (_, range) = reply.split_once(r#""diff":""#).ok_or("no diff")?;
            let range = range.split(['"', ' ']).next().ok_or("no end of the diff")?;
            let walked = walked::line(&self.root, range)?.ok_or("no changed line")?;
            reply = reply.replace("<file>:<line>", &walked);
        }
        let file = self.top.join("reply.json");
        fs::write(&file, reply)?;
        let said = self.review(&["--reply", hard_eng::git::path_text(&file)?])?;
        assert!(said.starts_with("hard-eng review: clean\n"), "{said}");
        Ok(())
    }
}

/// The places that the brief asks about, none when the question is not in it.
struct Brief {
    text: String,
    places: Vec<String>,
}

impl Brief {
    fn read(text: &str) -> Result<Brief, Box<dyn Error>> {
        assert!(text.starts_with("Review brief: round "), "{text}");
        let (own, _) = text
            .split_once("\nChanged files:\n")
            .ok_or("no list of files")?;
        Ok(Brief {
            text: text.to_owned(),
            places: places_of(own, QUESTION),
        })
    }
}

/// The lines of one question, up to the empty line that ends it.
fn places_of(text: &str, question: &str) -> Vec<String> {
    text.split_once(question).map_or(Vec::new(), |(_, rest)| {
        rest.lines()
            .skip(1)
            .map_while(|line| line.strip_prefix("  "))
            .map(str::to_owned)
            .collect()
    })
}

/// Each added file with the line that the brief names, from as many commits as the limit of ten places needs.
fn asks(name: &str, cases: &[(&str, &str, u32)]) -> Tested {
    for (number, some) in cases.chunks(10).enumerate() {
        let lab = Lab::new(&format!("{name}-{number}"), &[])?;
        let files: Vec<_> = some.iter().map(|(path, text, _)| (*path, *text)).collect();
        lab.commit(&files)?;
        let mut wanted: Vec<String> = some
            .iter()
            .map(|(path, _, line)| format!("{path}:{line}"))
            .collect();
        wanted.sort();
        assert_eq!(lab.brief()?.places, wanted);
    }
    Ok(())
}

fn asks_nothing(name: &str, files: &[(&str, &str)]) -> Tested {
    let lab = Lab::new(name, &[])?;
    lab.commit(files)?;
    let brief = lab.brief()?;
    assert_eq!(brief.places, Vec::<String>::new());
    assert!(!brief.text.contains("tell this failure"));
    let plain = format!("{BEFORE}Changed files:\n");
    // A line about a session has the question of rights, which is another one.
    let is_of_rights = files.iter().any(|(_, text)| text.contains("session"))
        && brief.text.contains("Lines of this change touch sign-in");
    assert!(
        brief.text.contains(&plain) || is_of_rights,
        "{}",
        brief.text
    );
    Ok(())
}

#[test]
fn a_line_that_names_an_author_gets_no_rights_question() -> Tested {
    let asked = "Lines of this change touch sign-in";
    let lab = Lab::new("hidden-author", &[])?;
    let names = "export const author = \"Ann\";\nexport const authority = authors[0];\n";
    lab.commit(&[("src/book.ts", names)])?;
    let brief = lab.brief()?;
    assert!(!brief.text.contains(asked), "{}", brief.text);
    for (at, line) in [
        "export const a = authorize(user);\n",
        "export const b = req.headers.authorization;\n",
        "export const c = useAuth();\n",
        "export const d = oauthClient;\n",
        "export const e = unauthorized();\n",
        "export const h = await webauthn.verify(reply);\n",
        "export const f = preauth(user);\n",
        "export const g = deauth(user);\n",
    ]
    .iter()
    .enumerate()
    {
        let lab = Lab::new(&format!("hidden-author-{at}"), &[])?;
        lab.commit(&[("src/book.ts", line)])?;
        let brief = lab.brief()?;
        assert!(brief.text.contains(asked), "{line}: {}", brief.text);
    }
    Ok(())
}

#[test]
fn a_database_error_that_reads_as_no_row_is_asked_about() -> Tested {
    let lab = Lab::new("hidden-row", &[])?;
    lab.commit(&[("src/invite.ts", ROW)])?;
    let brief = lab.brief()?;
    assert_eq!(brief.places, ["src/invite.ts:5"]);
    assert_eq!(brief.text.matches(QUESTION).count(), 1);
    let (before, rest) = brief.text.split_once(BEFORE).ok_or("no start")?;
    let (asked, after) = rest.split_once("Changed files:\n").ok_or("no files")?;
    assert!(asked.starts_with(QUESTION), "{asked}");
    assert_eq!(asked.lines().count(), 3, "{asked}");
    assert!(!before.contains("invite.ts"));
    assert!(after.starts_with("  src/invite.ts\n\nThe whole diff, "));
    Ok(())
}

#[test]
fn typescript_and_javascript_places_are_named() -> Tested {
    asks(
        "hidden-script",
        &[
            (
                "src/a.tsx",
                "export const Load = () =>\n  tables\n    .listRows({ id })\n    .then(show)\n    .catch(() => undefined);\nexport const View = () => <p>hi</p>;\n",
                5,
            ),
            (
                "src/b.js",
                "const status = await ai.setup().catch((error) => {\n  return false;\n});\n",
                1,
            ),
            (
                "src/c.ts",
                "try {\n  await api.get<Record<string, Set<string>>>(url);\n} catch (error: any) {\n  save({ messages: [] as any[] });\n}\nasync function f() {\n  try {\n    await api.get<Set<string>>(url);\n  } catch (error: any) {\n    return { messages: [] as any[] };\n  }\n}\n",
                9,
            ),
            (
                "src/d.mts",
                "const store = await closestStore(place).catch((e: unknown): Store | null => null);\n",
                1,
            ),
            (
                "src/e.ts",
                "export const list = () =>\n  load().catch(function () {\n    return Promise.resolve(new Map<string, number[]>());\n  });\n",
                2,
            ),
            (
                "src/f.jsx",
                "for (const id of ids) {\n  try {\n    show(await load(id));\n  } catch {\n    // The next one can work.\n    continue;\n  }\n}\n",
                4,
            ),
            (
                "src/g.cjs",
                "while (true) {\n  try {\n    await poll();\n  } catch (e) {\n    break;\n  }\n}\n",
                4,
            ),
            (
                "src/h.ts",
                "try {\n  for await (const row of db.rows()) take(row);\n} catch {}\n",
                3,
            ),
            (
                "src/i.ts",
                "async function f() {\n  try {\n    return await Promise.all(ids.map((id) => db.get(id)));\n  } catch {\n    return [];\n  }\n}\n",
                4,
            ),
            (
                "src/j.ts",
                "async function f() {\n  try {\n    return (await (await fetch(url)).json()).rows;\n  } catch (e) {\n    return EMPTY;\n  }\n}\n",
                4,
            ),
            (
                "src/k.ts",
                "export function readPrices(path: string) {\n  try {\n    return JSON.parse(readFileSync(path, \"utf8\"));\n  } catch {\n    return {};\n  }\n}\n",
                4,
            ),
            ("src/l.ts", "void beacon.send(sale).catch(() => {});\n", 1),
        ],
    )
}

#[test]
fn dart_places_are_named() -> Tested {
    asks(
        "hidden-dart",
        &[
            (
                "lib/a.dart",
                "Future<String?> email(String id) async {\n  try {\n    final row = await db.getRow(id);\n    return row.data['email'];\n  } on FormatException {\n    return null;\n  } on AppwriteException catch (_) {\n    return null;\n  }\n}\n",
                7,
            ),
            (
                "lib/b.dart",
                "Future<void> watch() async {\n  try {\n    await alarms.checkIn();\n  } catch (_) {}\n}\n",
                4,
            ),
            (
                "lib/c.dart",
                "Future<List> mail() {\n  return dio.get<Map<String, dynamic>>(url).catchError((_) {\n    return Future.value([]);\n  });\n}\n",
                2,
            ),
            (
                "lib/d.dart",
                "Future<Map<String, int>> counts() async {\n  try {\n    return await api.counts();\n  } on SocketException {\n    return const {};\n  }\n}\n",
                4,
            ),
            (
                "lib/e.dart",
                "Future<void> all() async {\n  try {\n    await for (final row in db.watch('rows')) {\n      take(row);\n    }\n  } catch (error, trace) {\n    return;\n  }\n}\n",
                6,
            ),
            (
                "lib/g.dart",
                "Future<int?> age() => api.age().catchError((_) => Future<int?>.value(null));\n",
                1,
            ),
            (
                "lib/f.dart",
                "Future<Set<int>> ids() => api.ids().catchError((_) => <int>{});\n",
                1,
            ),
        ],
    )
}

#[test]
fn python_places_are_named() -> Tested {
    asks(
        "hidden-python",
        &[
            (
                "app/a.py",
                "def names(client):\n    try:\n        return client.get('/names').json()\n    except Exception:\n        return []\n",
                4,
            ),
            (
                "app/b.py",
                "import subprocess\n\n\ndef size():\n    try:\n        return int(subprocess.run(['du'], check=True, capture_output=True).stdout)\n    except (OSError, ValueError):\n        ...\n",
                7,
            ),
            (
                "app/c.py",
                "\u{feff}def group(path):\n    try:\n        return path.read_text().split()\n    except* OSError:\n        pass\n",
                4,
            ),
            (
                "app/d.py",
                "async def rows(store):\n    for part in store.parts:\n        try:\n            yield await store.load(part)\n        except OSError:\n            continue\n",
                5,
            ),
            (
                "app/e.py",
                "async def rows(session):\n    try:\n        async with session.get('/rows') as reply:\n            return await reply.json()\n    except TimeoutError as late:\n        return dict()\n",
                5,
            ),
            (
                "app/f.py",
                "async def one(db):\n    try:\n        return await db.one()\n    except:\n        return None\n",
                4,
            ),
        ],
    )
}

#[test]
fn a_parse_a_cleanup_a_body_read_and_the_browser_are_not_asked_about() -> Tested {
    asks_nothing(
        "hidden-harmless",
        &[
            (
                "src/parse.ts",
                "export function parse(text: string) {\n  try {\n    return JSON.parse(text);\n  } catch {\n    return null;\n  }\n}\n",
            ),
            (
                "src/parse-later.ts",
                "async function f() {\n  try {\n    return await schema.parseAsync(JSON.parse(text));\n  } catch {\n    return null;\n  }\n}\n",
            ),
            (
                "src/link.ts",
                "export function host(text: string) {\n  try {\n    return new URL(text).host;\n  } catch {\n    return null;\n  }\n}\n",
            ),
            (
                "src/draft.ts",
                "try {\n  localStorage.setItem(key, draft);\n} catch {}\ntry {\n  await window.sessionStorage.setItem(key, await caches.open('a'));\n} catch {}\n",
            ),
            (
                "src/route.ts",
                "const body = await request.json().catch(() => null);\ntry {\n  take(await reply.text());\n} catch {}\n",
            ),
            (
                "src/commit.ts",
                "try {\n  await db.updateTransaction({ id, rollback: true });\n} catch {}\ntry {\n  await fetch(url, { method: 'DELETE' });\n} catch {}\ntry {\n  await tx.rollback();\n} catch {}\nawait removeCopy(name(id)).catch(() => {});\nawait db.from('drafts').delete().eq('id', id).catch(() => {});\n",
            ),
            (
                "src/play.ts",
                "setReady(true)\nvideo.play().catch(() => undefined)\n",
            ),
            (
                "src/inner.ts",
                "async function f() {\n  try {\n    button.onclick = async () => {\n      await save();\n    };\n  } catch {\n    return null;\n  }\n}\n",
            ),
            (
                "lib/close.dart",
                "Future<void> stop() async {\n  try {\n    await File(path).delete();\n    await _closeStream(id());\n  } catch (_) {}\n}\n",
            ),
            (
                "app/close.py",
                "async def stop(session):\n    try:\n        await session.close()\n        session.delete('/draft')\n    except Exception:\n        pass\n",
            ),
        ],
    )
}

#[test]
fn a_told_failure_an_expected_type_and_a_real_handler_are_not_asked_about() -> Tested {
    let deep = format!(
        "def f():\n    try:\n        open('a')\n    except OSError as e:\n        return {}\n",
        ["1"; 5000].join("+") + "+e"
    );
    asks_nothing(
        "hidden-told",
        &[
            (
                "src/log.ts",
                "try {\n  await db.getRow(id);\n} catch (error) {\n  report(error);\n}\n",
            ),
            (
                "src/tell.ts",
                "async function f() {\n  try {\n    return await db.getRow(id);\n  } catch {\n    return { state: 'failed' };\n  }\n}\nasync function g() {\n  try {\n    return await db.getRow(id);\n  } catch {\n    return 'Try it again later.';\n  }\n}\n",
            ),
            (
                "src/pass.ts",
                "const reply = await load().catch((problem) => problem);\nawait load(id).catch(next);\nawait load(id).catch(() => retry(id));\nawait load(id).catch(() => { throw new Late(); });\n",
            ),
            (
                "lib/parse.dart",
                "Future<int?> size() async {\n  try {\n    return int.parse(await store.read('size'));\n  } on FormatException {\n    return null;\n  } catch (_) {\n    rethrow;\n  }\n}\n",
            ),
            (
                "app/settings.py",
                "def settings(path):\n    try:\n        return path.read_text()\n    except (FileNotFoundError, KeyError):\n        return ''\n",
            ),
            ("app/deep.py", &deep),
        ],
    )
}

#[test]
fn tests_generated_files_other_files_and_broken_code_are_not_asked_about() -> Tested {
    let python =
        "def f(client):\n    try:\n        client.get('/a')\n    except Exception:\n        pass\n";
    asks_nothing(
        "hidden-other",
        &[
            ("tests/invite.ts", ROW),
            ("src/invite.test.ts", ROW),
            ("src/invite_test.py", python),
            ("app/test_invite.py", python),
            ("app/conftest.py", python),
            ("e2e/invite.ts", ROW),
            ("docs/invite.md", ROW),
            (
                "src/api.ts",
                &format!("// This file was generated by openapi-typescript\n{ROW}"),
            ),
            ("node_modules/a/index.js", ROW),
            (
                "app/broken.py",
                "try:\n    client.get(\nexcept Exception:\n    pass\n",
            ),
            (
                "src/broken.ts",
                "try {\n  await db.get(;\n} catch {\n  return ((;\n",
            ),
            ("src/zero.ts", &format!("{ROW}\0")),
        ],
    )
}

#[test]
fn broken_code_hides_no_place_in_the_rest_of_the_file() -> Tested {
    asks(
        "hidden-half",
        &[(
            "src/half.ts",
            &format!("{ROW}\nconst value = = 3;\nexport {{}};\n"),
            5,
        )],
    )
}

#[test]
fn an_old_block_is_asked_about_only_when_the_change_touches_it() -> Tested {
    let lab = Lab::new("hidden-old", &[("src/invite.ts", ROW)])?;
    let more = format!("// first\n{ROW}export {{}};\n").replace("toInvite", "asInvite");
    lab.commit(&[("src/invite.ts", &more)])?;
    assert!(lab.brief()?.places.is_empty());
    let changed = more.replace("return null;\n  }\n}", "return undefined;\n  }\n}");
    lab.commit(&[("src/invite.ts", &changed)])?;
    assert_eq!(lab.brief()?.places, ["src/invite.ts:7"]);
    Ok(())
}

#[test]
fn a_moved_file_and_a_deleted_file_are_not_asked_about() -> Tested {
    let lab = Lab::new(
        "hidden-moved",
        &[
            ("src/invite.ts", ROW),
            ("src/gone.ts", &format!("{ROW}//\n")),
        ],
    )?;
    lab.git(&["mv", "src/invite.ts", "src/moved.ts"])?;
    lab.git(&["rm", "-q", "src/gone.ts"])?;
    lab.save()?;
    assert!(lab.brief()?.places.is_empty());
    Ok(())
}

#[test]
fn a_later_round_asks_only_about_the_lines_of_its_own_diff() -> Tested {
    let lab = Lab::new("hidden-round", &[])?;
    lab.commit(&[("src/old.ts", ROW), ("src/more.txt", "a longer text\n")])?;
    assert_eq!(lab.brief()?.places, ["src/old.ts:5"]);
    lab.read_clean()?;
    lab.commit(&[("src/new.ts", ROW)])?;
    let later = lab.brief()?;
    assert!(later.text.starts_with("Review brief: round 2 of "));
    assert_eq!(later.places, ["src/new.ts:5"]);
    lab.read_clean()?;
    lab.commit(&[("src/app.py", "value = 3\n")])?;
    assert!(lab.brief()?.places.is_empty());
    Ok(())
}

#[test]
fn a_later_round_after_a_rebase_asks_only_about_its_new_lines() -> Tested {
    let lab = Lab::new("hidden-rebase", &[])?;
    let base = lab.git(&["rev-parse", "HEAD"])?;
    lab.git(&["branch", "side"])?;
    lab.commit(&[("src/old.ts", ROW), ("src/more.txt", "a longer text\n")])?;
    assert_eq!(lab.brief()?.places, ["src/old.ts:5"]);
    lab.read_clean()?;
    lab.git(&["checkout", "-q", "side"])?;
    lab.commit(&[("base.txt", "of the base\n")])?;
    lab.git(&["checkout", "-q", "-"])?;
    lab.git(&["rebase", "-q", "--onto", "side", base.trim()])?;
    lab.commit(&[("src/new.ts", ROW)])?;
    let later = lab.brief()?;
    assert!(later.text.contains("HEAD does not hold the last read head"));
    assert_eq!(later.places, ["src/new.ts:5"]);
    Ok(())
}

#[test]
fn ten_places_are_named_and_the_rest_is_counted() -> Tested {
    let lab = Lab::new("hidden-many", &[])?;
    lab.commit(&[("src/many of [id]/ü.ts", &ROW.repeat(10))])?;
    let places = lab.brief()?.places;
    assert_eq!(places.len(), 10);
    assert_eq!(
        places.first().map(String::as_str),
        Some("src/many of [id]/%C3%BC.ts:5")
    );
    assert_eq!(
        places.last().map(String::as_str),
        Some("src/many of [id]/%C3%BC.ts:77")
    );
    lab.commit(&[("src/many of [id]/ü.ts", &ROW.repeat(13))])?;
    let places = lab.brief()?.places;
    assert_eq!(places.len(), 11);
    assert_eq!(places.last().map(String::as_str), Some("and 3 more"));
    let on_one_line = ROW.replace('\n', " ").repeat(3);
    lab.commit(&[("src/many of [id]/ü.ts", ""), ("src/one.ts", &on_one_line)])?;
    assert_eq!(lab.brief()?.places, ["src/one.ts:1"]);
    Ok(())
}
