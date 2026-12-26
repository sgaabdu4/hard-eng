//! `verify` with code that asks a database while its tests run: with the real Bun.

mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const JOB: &str = "database-calls";
const ORDERS: &str = "packages/shared/src/orders.ts";
const STORE: &str = "export interface Row {
	id: string;
	owner: string;
}
export interface Store {
	get(table: string, id: string): Promise<Row | undefined>;
	list(table: string): Promise<Row[]>;
	update(table: string, id: string, owner: string): Promise<void>;
}
";
const REMOTE: &str = "import type { TablesDB } from \"node-appwrite\";
import type { Row, Store } from \"./store\";

export class RemoteStore implements Store {
	constructor(private readonly tables: TablesDB) {}
	async get(table: string, id: string): Promise<Row | undefined> {
		return this.tables.getRow(table, id);
	}
	async list(table: string): Promise<Row[]> {
		return this.tables.listRows(table);
	}
	async update(table: string, id: string, owner: string): Promise<void> {
		await this.tables.updateRow(table, id, owner);
	}
}
";
const TEST: &str = "import { expect, test } from \"bun:test\";
import { ownerOf, take } from \"./orders\";
import type { Row, Store } from \"./store\";

class MemoryStore implements Store {
	rows = [\"o1\", \"o2\", \"o3\"].map((id): Row => ({ id, owner: \"ann\" }));
	async get(_table: string, id: string) {
		return this.rows.find((row) => row.id === id);
	}
	async list(_table: string) {
		return this.rows;
	}
	async update(_table: string, id: string, owner: string) {
		this.rows = this.rows.map((row) => (row.id === id ? { id, owner } : row));
	}
}

test(\"an order has an owner\", async () => {
	const store = new MemoryStore();
	expect(await ownerOf(store, \"o1\")).toBe(\"ann\");
	expect(await ownerOf(store, \"o1\")).toBe(\"ann\");
});

test(\"a person takes orders\", async () => {
	const store = new MemoryStore();
	await take(store, \"bob\");
	expect(store.rows.map((row) => row.owner)).toContain(\"bob\");
});
";
const OWNER: &str = "
export async function ownerOf(store: Store, id: string) {
	return (await store.get(\"orders\", id))?.owner;
}
";
/// Reads the same order once more than it must.
const OWNER_TWICE: &str = "
export async function ownerOf(store: Store, id: string) {
	const order = await store.get(\"orders\", id);
	if (order === undefined) return undefined;
	return nameOf(store, id);
}

async function nameOf(store: Store, id: string) {
	return (await store.get(\"orders\", id))?.owner;
}
";
const TAKE: &str = "
export async function take(store: Store, person: string) {
	await store.update(\"orders\", \"o1\", person);
}
";
const TAKE_ALL: &str = "
export async function take(store: Store, person: string) {
	for (const order of await store.list(\"orders\")) {
		await store.update(\"orders\", order.id, person);
	}
}
";

fn orders(parts: &[&str]) -> String {
    format!(
        "import type {{ Store }} from \"./store\";\n{}",
        parts.concat()
    )
}

/// A project whose base holds this code.
fn project(name: &str, code: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    for (file, text) in [
        ("packages/shared/src/store.ts", STORE),
        ("packages/shared/src/remote.ts", REMOTE),
        ("packages/shared/src/orders.test.ts", TEST),
        (ORDERS, code),
    ] {
        write(&repo.root, file, text)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "orders"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

/// What `verify` says about this code in the place of that of the base, and how the job ends.
fn judged(repo: &Repo, code: &str) -> Result<(String, Option<Outcome>), Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    fs::create_dir_all(&repo.records)?;
    repo.edit(ORDERS, |_| code.to_owned())?;
    let out = repo.run("verify")?;
    let said = [text(&out.stdout), text(&out.stderr)].concat();
    let end = repo.records(&[JOB])?.remove(JOB).map(|one| one.result);
    Ok((said, end))
}

#[test]
fn a_change_that_asks_the_same_twice_or_row_by_row_is_stopped() -> Fine {
    let repo = project("db-calls-waste", &orders(&[OWNER, TAKE]))?;
    let (said, end) = judged(&repo, &orders(&[OWNER_TWICE, TAKE_ALL]))?;
    assert_eq!(end, Some(Outcome::Failure), "{said}");
    for line in [
        "packages/shared/src/orders.ts:10 database-asked-twice: `get(\"orders\", ...)` was already asked in ownerOf (line 4). Pass that on, or name this one fresh... to read again",
        "packages/shared/src/orders.ts:15 database-one-by-one: `update(\"orders\", ...)` was asked 3 times, once for each row of `list` (line 14). Ask once for all of them, or put `each` in the name of this function",
    ] {
        assert!(said.contains(line), "no {line:?} in {said}");
    }
    Ok(())
}

#[test]
fn a_new_answer_an_old_waste_and_a_fresh_read_on_purpose_are_no_waste() -> Fine {
    let repo = project("db-calls-old", &orders(&[OWNER_TWICE, TAKE_ALL]))?;
    repo.append(ORDERS, "\nexport const TABLE = \"orders\";\n")?;
    let with_more = fs::read_to_string(repo.root.join(ORDERS))?;
    let after_a_write = OWNER_TWICE.replace(
        "	return nameOf",
        "	await store.update(\"orders\", id, order.owner);\n	return nameOf",
    );
    let one_take = TAKE_ALL.replace(
        "await store.update",
        "if (order.id === \"o1\") await store.update",
    );
    for (case, code) in [
        ("the base has it too", with_more),
        ("a write is between", orders(&[&after_a_write, TAKE_ALL])),
        (
            "the name says it",
            orders(&[&OWNER_TWICE.replace("nameOf", "freshNameOf"), TAKE_ALL]),
        ),
        (
            "the name of the answer says it",
            orders(&[
                &OWNER_TWICE
                    .replace("const order =", "const row =")
                    .replace("(order", "(row")
                    .replace(
                        "return (await store.get(\"orders\", id))?.owner",
                        "const latest = await store.get(\"orders\", id);\n	return latest?.owner",
                    ),
                TAKE_ALL,
            ]),
        ),
        ("one row is no loop", orders(&[OWNER, &one_take])),
    ] {
        let (said, end) = judged(&repo, &code)?;
        assert_eq!(end, Some(Outcome::Success), "{case}: {said}");
        assert!(!said.contains(JOB), "{case}: {said}");
    }
    Ok(())
}

#[test]
fn a_run_with_a_failed_test_judges_nothing_and_says_so() -> Fine {
    let repo = project("db-calls-red", &orders(&[OWNER, TAKE]))?;
    let code = orders(&[OWNER_TWICE, &TAKE.replace("person)", "\"eve\")")]);
    let (said, end) = judged(&repo, &code)?;
    assert_eq!(end, Some(Outcome::Success), "{said}");
    let line = "not judged: database-calls: the project root: the tests do not pass with the counting in them";
    assert!(said.contains(line), "{said}");
    Ok(())
}
