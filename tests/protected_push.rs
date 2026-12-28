mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const RELEASE: &str = ".github/workflows/release.yml";
const BY_HAND: &str = "on: { workflow_dispatch: {} }\n";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, "")?;
    repo.append(path, body)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn job(steps: &str) -> String {
    format!(
        "jobs:\n  publish:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n{steps}"
    )
}

fn run(command: &str) -> String {
    let lines: Vec<String> = command
        .lines()
        .map(|line| format!("          {line}\n"))
        .collect();
    job(&format!("      - run: |\n{}", lines.concat()))
}

/// The line about the push after one check, or none.
fn said(repo: &Repo) -> Result<Option<String>, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    let mut lines = said.lines();
    let line = lines.find(|line| line.starts_with("own-rules: ") && line.contains(" writes to `"));
    let is_red = record.map(|it| it.result) == Some(Outcome::Failure);
    assert_eq!(is_red, said.contains("push-to-protected-branch"), "{said}");
    assert_eq!(is_red, line.is_some(), "{said}");
    Ok(line.map(str::to_owned))
}

#[test]
fn a_workflow_that_pushes_to_the_protected_branch_is_named_when_it_comes_in() -> Fine {
    let mut repo = ready("push-protected")?;
    let atomic = "git push --atomic origin `\n  \"$env:RELEASE_SHA`:refs/heads/main\" `\n  \"refs/tags/$env:UPDATE_TAG\"";
    put(&repo, RELEASE, &format!("{BY_HAND}{}", run(atomic)))?;
    let line = said(&repo)?.ok_or("nothing said")?;
    assert_eq!(
        line,
        "own-rules: .github/workflows/release.yml: job `publish`: `git push --atomic origin \"$env:RELEASE_SHA:refs/heads/main\" \"refs/tags/$env:UPDATE_TAG\"` writes to `main`, which only a pull request may change"
    );
    commit(&mut repo)?;
    put(
        &repo,
        RELEASE,
        &format!("# One more line.\n{BY_HAND}{}", run(atomic)),
    )?;
    assert_eq!(said(&repo)?, None, "what was there before stops nothing");
    Ok(())
}

#[test]
fn each_way_to_write_the_branch_is_found_and_a_tag_or_another_branch_is_free() -> Fine {
    let repo = ready("push-ways")?;
    let script = |body: &str| put(&repo, "scripts/publish.mjs", body);
    let push_main = "on: { push: { branches: [main] } }\n";
    let commit_action = "      - uses: stefanzweifel/git-auto-commit-action@v7\n";
    let pages = "        with: { branch: gh-pages }\n";
    let bad = [
        ("bare", run("git commit -am one\ngit push")),
        ("head", run("git push origin HEAD")),
        (
            "name",
            run("git push origin \"HEAD:${{ github.ref_name }}\""),
        ),
        (
            "variable",
            run("git push origin \"$GITHUB_REF_NAME\" --follow-tags"),
        ),
        ("folder", run("git -C site push origin main")),
        ("action", job(commit_action)),
        ("script", run("node scripts/publish.mjs")),
        ("again", run("until git push; do sleep 5; done")),
        (
            "own-url",
            run("git remote set-url origin https://x@github.com/${GITHUB_REPOSITORY}\ngit push"),
        ),
        (
            "own-ref",
            job(
                "      - uses: actions/checkout@v6\n        with: { ref: \"${{ github.ref_name }}\" }\n      - run: git push\n",
            ),
        ),
        (
            "main-name",
            job("      - if: github.ref_name == 'main'\n        run: git push\n"),
        ),
        (
            "main-only",
            job("      - if: github.ref == 'refs/heads/main'\n        run: git push\n"),
        ),
    ];
    script("execFileSync(\"git\", [\"push\", \"origin\", \"HEAD:main\"]);\n")?;
    for (name, body) in bad {
        put(&repo, RELEASE, &format!("{push_main}{body}"))?;
        assert!(said(&repo)?.is_some(), "{name}");
    }
    let good = [
        ("tag", run("git push origin \"refs/tags/$TAG\"")),
        (
            "token",
            run("git push \"https://x:${TOKEN}@github.com/${GITHUB_REPOSITORY}.git\" \"$TAG\""),
        ),
        ("tags", run("git push --tags")),
        (
            "new-branch",
            run("git switch -c version\ngit push origin HEAD"),
        ),
        ("pages", job(&format!("{commit_action}{pages}"))),
        (
            "spoken",
            run("echo \"now run git push origin main\"\n# git push origin main"),
        ),
        ("trial", run("git push --dry-run origin HEAD:main")),
        (
            "other",
            run("git push https://github.com/one/other.git HEAD:main"),
        ),
        (
            "host",
            run("git push heroku main\ngit push https://x:$T@huggingface.co/spaces/a/b main"),
        ),
        (
            "clone",
            run("git clone https://github.com/a/tap tap\ncd tap\ngit push"),
        ),
        (
            "wiki",
            job(
                "      - uses: actions/checkout@v6\n        with: { repository: \"${{ github.repository }}.wiki\", path: wiki }\n      - run: cd wiki && git push\n",
            ),
        ),
        (
            "known-branch",
            run("git fetch origin gh-pages\ngit checkout gh-pages\ngit push"),
        ),
        (
            "for-requests",
            job("      - if: github.event_name == 'pull_request'\n        run: git push\n"),
        ),
        (
            "no-push",
            job("      - uses: EndBug/add-and-commit@v9\n        with: { push: false }\n"),
        ),
        ("printed", run("cat <<EOF\ngit push origin main\nEOF")),
        (
            "read",
            run("git fetch origin +refs/heads/main:refs/remotes/origin/main"),
        ),
        ("script", run("node scripts/publish.mjs")),
        ("kept", run("NEXT=\"git push origin main\"\necho \"$NEXT\"")),
        (
            "ref-name",
            job("      - if: github.ref_name == 'develop'\n        run: git push\n"),
        ),
    ];
    script(
        "console.log(`Next:\n  git push origin main\n`);\nconsole.log(\"git push origin main\");\nthrow new Error(\"Run git push origin main yourself\");\nconst words = [\n  \"git push origin main\",\n];\n",
    )?;
    for (name, body) in good {
        put(&repo, RELEASE, &format!("{push_main}{body}"))?;
        assert_eq!(said(&repo)?, None, "{name}");
    }
    let push = run("git push");
    for on in [
        "{ pull_request: {} }",
        "{ push: { branches: [work] } }",
        "{ push: { tags: [v1] } }",
    ] {
        put(&repo, RELEASE, &format!("on: {on}\n{push}"))?;
        assert_eq!(said(&repo)?, None, "{on}");
    }
    Ok(())
}
