use hard_eng::git::Edit;
use hard_eng::small_change::{Parts, small};
use std::collections::BTreeSet;

fn edit(path: &str, added: usize, removed: usize) -> Edit {
    Edit {
        path: path.into(),
        is_plain: true,
        is_edit: true,
        lines: Some((added, removed)),
    }
}

fn judged(edits: &[Edit]) -> Option<String> {
    let parts = Parts {
        packages: BTreeSet::from(["packages/site".to_owned()]),
        taken_in: BTreeSet::from(["docs/taken.md".to_owned()]),
    };
    small(edits, &parts)
}

#[test]
fn a_change_up_to_three_files_and_twenty_lines_is_small() {
    let three = [edit("a.ts", 10, 5), edit("b.ts", 4, 0), edit("c.ts", 0, 1)];
    assert_eq!(
        judged(&three).as_deref(),
        Some("a small change (3 files, 20 lines)")
    );
    assert_eq!(judged(&[edit("a.ts", 11, 10)]), None);
    let four = ["a.ts", "b.ts", "c.ts", "d.ts"].map(|path| edit(path, 1, 0));
    assert_eq!(judged(&four), None);
    assert_eq!(judged(&[]).as_deref(), Some("no changed file"));
}

#[test]
fn a_file_that_is_added_deleted_renamed_linked_or_binary_makes_a_change_not_small() {
    let whole = edit("a.ts", 1, 1);
    assert!(judged(std::slice::from_ref(&whole)).is_some());
    let rows = [
        Edit {
            is_edit: false,
            ..whole.clone()
        },
        Edit {
            is_plain: false,
            ..whole.clone()
        },
        Edit {
            lines: None,
            ..whole.clone()
        },
    ];
    for row in rows {
        assert_eq!(judged(&[whole.clone(), row.clone()]), None, "{row:?}");
    }
}

#[test]
fn only_a_plain_source_file_or_document_can_be_small() {
    for path in [
        "package.json",
        "packages/a/package.json",
        "app/pubspec.yaml",
        "bun.lock",
        "hard-eng.json",
        "features/total/criteria.json",
        "AGENTS.md",
        "docs/Claude.md",
        "tsconfig.build.json",
        ".env.staging",
        "requirements-dev.txt",
        "db/seed.sql",
        "db/schema.rb",
        "supabase/config.toml",
        "firestore.rules",
        "infra/main.tf",
        "Dockerfile",
        "Makefile",
        "gate.sh",
        "build.rs",
        "scripts/deploy.ts",
        "svc/eslint.config.js",
        "svc/.eslintrc.js",
        ".circleci/run.py",
        ".github/actions/a.yml",
        "a/.claude/rules/b.md",
        "db/migrations/1.ts",
    ] {
        assert_eq!(judged(&[edit(path, 1, 0)]), None, "{path}");
    }
    for path in [
        "src/package.ts",
        "src/hooks/use-total.ts",
        "src/commands/run.rs",
        "README.md",
        "lib/a.dart",
    ] {
        assert!(judged(&[edit(path, 1, 0)]).is_some(), "{path}");
    }
}

#[test]
fn a_test_may_gain_lines_and_lose_none() {
    for path in [
        "a.test.ts",
        "lib/a_test.dart",
        "test_a.py",
        "tests/help.ts",
        "e2e/walk.ts",
        "a_spec.rb",
        "spec_helper.rb",
        "src/FooTest.java",
        "src/FooTests.swift",
        "Foo.Tests/x.cs",
        "cypress/a.cy.ts",
        "conftest.py",
        "testdata/x.go",
        "src/tests.py",
        "test.js",
        "login-test.js",
        "login_tests.rs",
        "src/LoginSpec.kt",
        "src/TestLogin.java",
        "src/LoginIT.java",
        "login.e2e-spec.ts",
        "a.integration.ts",
        "integration-tests/a.ts",
        "__mocks__/a.ts",
        "app/src/androidTest/a.kt",
    ] {
        assert!(judged(&[edit(path, 2, 0)]).is_some(), "{path}");
        assert_eq!(judged(&[edit(path, 2, 1)]), None, "{path}");
    }
    for path in [
        "src/contest.ts",
        "src/latest.rs",
        "src/specials.ts",
        "src/title.ts",
    ] {
        assert!(judged(&[edit(path, 2, 1)]).is_some(), "{path}");
    }
}

#[test]
fn documents_need_no_review_whatever_their_number_and_size() {
    let long = Edit {
        is_edit: false,
        ..edit("docs/guide.md", 900, 0)
    };
    let four = ["a.md", "b.md", "docs/c.md"].map(|path| edit(path, 90, 9));
    let all = [&four[..], std::slice::from_ref(&long)].concat();
    assert_eq!(judged(&all).as_deref(), Some("a change of documents only"));
    let link = Edit {
        is_plain: false,
        ..long.clone()
    };
    for other in [
        edit("a.ts", 1, 0),
        edit("AGENTS.md", 1, 0),
        edit("skills/x/ref.md", 60, 0),
        edit(".windsurf/rules/a.md", 60, 0),
        edit("text/block.md", 60, 0),
        edit("packages/site/post.md", 30, 0),
        edit("docs/taken.md", 30, 0),
        link,
    ] {
        assert_eq!(judged(&[long.clone(), other.clone()]), None, "{other:?}");
    }
    let near = edit("packages/site-notes/post.md", 30, 0);
    assert!(judged(&[near]).is_some());
}

#[test]
fn in_a_package_at_the_top_only_the_top_and_docs_hold_documents() {
    let parts = Parts {
        packages: BTreeSet::from([String::new()]),
        ..Parts::default()
    };
    for path in ["README.md", "docs/a.md", "docs/b/c.md"] {
        assert!(small(&[edit(path, 30, 0)], &parts).is_some(), "{path}");
    }
    for path in ["src/pages/a.md", "documents/a.md", "src/docs/a.md"] {
        assert_eq!(small(&[edit(path, 30, 0)], &parts), None, "{path}");
    }
}
