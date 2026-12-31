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
    // The run that finds out why stands on the memory of the tests: a second booking could wait for the first one for ever.
    let told = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
    let said = text(&told.stderr);
    if !cfg!(target_os = "macos") {
        assert!(said.contains("memory booking: starts, js-test "), "{said}");
    }
    assert!(!said.contains("database-calls project"), "{said}");
    Ok(())
}

#[test]
fn a_base_that_cannot_be_counted_gets_the_places_named_and_no_stop() -> Fine {
    let mut repo = project("db-calls-red-base", &orders(&[OWNER, TAKE]))?;
    let sum = "\ntest(\"addition\", () => {\n\texpect(2 + 2).toBe(4);\n});\n";
    let file = "packages/shared/src/orders.test.ts";
    repo.append(file, &sum.replace("toBe(4)", "toBe(5)"))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "a red test"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    write(&repo.root, file, &format!("{TEST}{sum}"))?;
    let code = orders(&[OWNER_TWICE, TAKE]);
    let (said, end) = judged(&repo, &code)?;
    assert_eq!(end, Some(Outcome::Success), "{said}");
    let places = "packages/shared/src/orders.ts:4, packages/shared/src/orders.ts:10";
    let line = format!(
        "not judged: database-calls: the project root: the code before the change cannot be counted: the tests do not pass with the counting in them. This change can have added a repeated question at: {places}. Next step: read them; when one is new, ask once."
    );
    assert!(said.contains(&line), "{said}");
    let tree = ws::single_entry(&repo.records)?.ok_or("no records")?;
    let evidence = fs::read_to_string(tree.join("database-calls.txt"))?;
    let line = format!("not judged by database-calls: {places}\n");
    assert!(evidence.contains(&line), "{evidence}");

    let healthy = project("db-calls-healthy-base", &orders(&[OWNER, TAKE]))?;
    write(&healthy.root, file, &format!("{TEST}{sum}"))?;
    let (said, end) = judged(&healthy, &code)?;
    assert_eq!(end, Some(Outcome::Failure), "{said}");
    Ok(())
}

#[test]
fn a_changed_file_that_asks_nothing_is_read_as_before_on_the_code_before_the_change() -> Fine {
    let mut repo = project("db-calls-old-import", &orders(&[OWNER, TAKE]))?;
    let view = "packages/shared/src/view.ts";
    write(&repo.root, view, "export const title = \"Items\";\n")?;
    let file = "packages/shared/src/orders.test.ts";
    repo.append(file, "\nimport { title } from \"./view\";\ntest(\"title\", () => expect(title).toBe(\"Items\"));\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "a title"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    write(
        &repo.root,
        view,
        "import { category } from \"./orders\";\nexport const title = category;\n",
    )?;
    let label = "\nexport const category = \"Items\";\n";
    let (said, end) = judged(&repo, &orders(&[OWNER_TWICE, TAKE, label]))?;
    assert_eq!(end, Some(Outcome::Failure), "{said}");
    assert!(said.contains("database-asked-twice"), "{said}");
    Ok(())
}

#[test]
fn a_test_that_passed_on_its_second_try_is_no_fault_of_the_counting() -> Fine {
    let repo = project("db-calls-second-try", &orders(&[OWNER, TAKE]))?;
    let mark = repo.root.with_extension("tried");
    let flaky = format!(
        "\ntest(\"second try\", () => {{\n\tconst tried = existsSync({mark:?});\n\twriteFileSync({mark:?}, \"\");\n\texpect(tried).toBe(true);\n}}, {{ retry: 1 }});\n"
    );
    write(
        &repo.root,
        "packages/shared/src/orders.test.ts",
        &format!("import {{ existsSync, writeFileSync }} from \"node:fs\";\n{TEST}{flaky}"),
    )?;
    let (said, end) = judged(&repo, &orders(&[OWNER_TWICE, TAKE]))?;
    assert!(mark.exists(), "{said}");
    let line = "failed test: second try: it failed first and passed only when it ran again";
    assert!(said.contains(line), "{said}");
    assert_eq!(end, Some(Outcome::Failure), "{said}");
    fs::remove_file(mark)?;
    Ok(())
}

#[test]
fn a_failed_call_that_nobody_waits_for_fails_the_tests_as_before() -> Fine {
    let repo = project("db-calls-floating", &orders(&[OWNER, TAKE]))?;
    let test = TEST
        .replace(
            "this.rows = this.rows.map",
            "throw new Error(`${id} is locked`);\n\t\tthis.rows = this.rows.map",
        )
        .replace(
            "await take(store, \"bob\");",
            "await take(store, \"bob\");\n\tawait Bun.sleep(5);",
        )
        .replace("toContain", "not.toContain");
    write(&repo.root, "packages/shared/src/orders.test.ts", &test)?;
    let code = orders(&[
        OWNER,
        &TAKE.replace("await store.update", "void store.update"),
    ]);
    let (said, _) = judged(&repo, &code)?;
    assert!(said.contains("o1 is locked"), "{said}");
    Ok(())
}

/// Each function asks as often as it must, though it looks like waste.
const GOOD: &str = "import { CachedStore } from \"./cached\";
import { handOver } from \"./remote\";
import type { Row, Settings, Store, Users } from \"./store\";

export async function ofTwoStores(users: Users, settings: Settings, id: string) {
	const user = await users.get(id);
	const own = await settings.get(id);
	return `${user?.name} ${own?.theme}`;
}

async function around(store: Store, change: () => Promise<unknown>) {
	const before = await store.get(\"orders\", \"o1\");
	await change();
	const after = await store.get(\"orders\", \"o1\");
	return [before?.owner, after?.owner];
}

export const afterApproval = (store: Store) =>
	around(store, () => store.approve(\"orders\", \"o1\"));

export const afterTransaction = (store: Store) =>
	around(store, () =>
		store.withTransaction(async (tx) => {
			await tx.update(\"orders\", \"o1\", \"bob\");
		}),
	);

export const afterHelper = (store: Store) =>
	around(store, () => handOver(store, \"o1\", \"bob\"));

export const afterOptional = (store: Store, writer: Store | undefined) =>
	around(store, async () => writer?.update(\"orders\", \"o1\", \"bob\"));

export async function throughCache(plain: Store, id: string) {
	const store = new CachedStore(plain);
	const row = await store.get(\"orders\", id);
	const again = await store.get(\"orders\", id);
	return row?.owner === again?.owner;
}

export async function optional(store: Store, id: string, box?: { store: Store }): Promise<Row | undefined> {
	const row = await box?.store.get(\"orders\", id).then((one) => one);
	return row ?? (await store.get(\"orders\", id));
}

export async function ofTwoSets(store: Store) {
	const some = await store.find({ ids: new Set([\"o1\"]) });
	const more = await store.find({ ids: new Set([\"o2\", \"o3\"]) });
	return some.length + more.length;
}

export const once = async (store: Store, id: string) => (await store.get(\"orders\", id))?.owner;
";
const NAMES: &str = "const store = new Map<string, string>([[\"a\", \"Ann\"]]);

export function nameOf(id: string) {
	if (store.get(id) === undefined) return \"none\";
	return store.get(id);
}
";
const CACHED: &str = "import type { Row, Store } from \"./store\";

/** Asks for each row once. */
export class CachedStore implements Store {
	private readonly known = new Map<string, Promise<Row | undefined>>();
	constructor(private readonly inner: Store) {}
	get(table: string, id: string): Promise<Row | undefined> {
		const key = `${table}/${id}`;
		const found = this.known.get(key) ?? this.inner.get(table, id);
		this.known.set(key, found);
		return found;
	}
	list(table: string): Promise<Row[]> {
		return this.inner.list(table);
	}
	find(filter: { ids: Set<string> }): Promise<Row[]> {
		return this.inner.find(filter);
	}
	approve(table: string, id: string): Promise<Row | undefined> {
		return this.inner.approve(table, id);
	}
	update(table: string, id: string, owner: string): Promise<void> {
		return this.inner.update(table, id, owner);
	}
	withTransaction<T>(work: (tx: Pick<Store, \"update\">) => Promise<T>): Promise<T> {
		return this.inner.withTransaction(work);
	}
}
";
const MORE_STORES: &str = "	find(filter: { ids: Set<string> }): Promise<Row[]>;
	approve(table: string, id: string): Promise<Row | undefined>;
	withTransaction<T>(work: (tx: Pick<Store, \"update\">) => Promise<T>): Promise<T>;
}
export interface Users {
	get(id: string): Promise<{ name: string } | undefined>;
}
export interface Settings {
	get(id: string): Promise<{ theme: string } | undefined>;
}
";
const MORE_REMOTE: &str = "
export class RemoteUsers implements Users {
	constructor(private readonly tables: TablesDB) {}
	async get(id: string) {
		return this.tables.getRow(\"users\", id);
	}
}
export class RemoteSettings implements Settings {
	constructor(private readonly tables: TablesDB) {}
	async get(id: string) {
		return this.tables.getRow(\"settings\", id);
	}
}
export async function handOver(store: Store, id: string, person: string) {
	await store.update(\"orders\", id, person);
}
";
const MORE_MEMORY: &str = "	async find(filter: { ids: Set<string> }) {
		return this.rows.filter((row) => filter.ids.has(row.id));
	}
	async approve(_table: string, id: string) {
		this.rows = this.rows.map((row) => (row.id === id ? { id, owner: \"yes\" } : row));
		return this.rows.find((row) => row.id === id);
	}
	async withTransaction<T>(work: (tx: MemoryStore) => Promise<T>) {
		return work(this);
	}
	async list(";
const GOOD_TESTS: &str = "
const shared = new MemoryStore();
test(\"one line\", async () => expect(await once(shared, \"o1\")).toBe(\"ann\"));
test(\"one more line\", async () => expect(await once(shared, \"o1\")).not.toBe(\"bob\"));

test(\"the same answer each time\", async () => {
	expect(await once(shared, \"o2\")).toBe(await once(shared, \"o2\"));
	for (const id of [\"o3\", \"o3\"]) expect(await once(shared, id)).toBe(\"ann\");
});

test(\"good\", async () => {
	const users = { get: async () => ({ name: \"ann\" }) };
	const settings = { get: async () => ({ theme: \"dark\" }) };
	expect(await good.ofTwoStores(users, settings, \"u1\")).toBe(\"ann dark\");
	expect(await good.afterApproval(new MemoryStore())).toEqual([\"ann\", \"yes\"]);
	expect(await good.afterTransaction(new MemoryStore())).toEqual([\"ann\", \"bob\"]);
	expect(await good.afterHelper(new MemoryStore())).toEqual([\"ann\", \"bob\"]);
	const store = new MemoryStore();
	expect(await good.afterOptional(store, store)).toEqual([\"ann\", \"bob\"]);
	expect(await good.throughCache(shared, \"o1\")).toBe(true);
	expect((await good.optional(shared, \"o1\"))?.owner).toBe(\"ann\");
	expect(await good.ofTwoSets(shared)).toBe(3);
	expect(nameOf(\"a\")).toBe(\"Ann\");
	expect(await label(shared, \"o9\")).toBe(\"none\");
	expect(await label(shared, \"o1\")).toBe(\"ann\");
	expect(await ownerOf(shared, \"o1\")).toBe(\"ann\");
});
";
/// It had this waste before there was a test for it.
const LABEL: &str = "import type { Store } from \"./store\";

export async function label(store: Store, id: string) {
	const row = await store.get(\"orders\", id);
	if (row === undefined) return \"\";
	return `${(await store.get(\"orders\", id))?.owner}`;
}
";

#[test]
fn code_that_must_ask_again_is_no_waste() -> Fine {
    let mut repo = project("db-calls-good", &orders(&[OWNER, TAKE]))?;
    let file = |name: &str| format!("packages/shared/src/{name}");
    write(&repo.root, &file("label.ts"), LABEL)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "label"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let start = TEST.split("test(").next().unwrap_or_default();
    let tests = [
        "import { label } from \"./label\";\nimport * as good from \"./good\";\nimport { nameOf } from \"./names\";\n",
        &start
            .replace("ownerOf, take", "ownerOf")
            .replacen("	async list(", MORE_MEMORY, 1),
        "const once = good.once;\n",
        GOOD_TESTS,
    ];
    for (name, text) in [
        (
            "store.ts",
            STORE.trim_end().trim_end_matches('}').to_owned() + MORE_STORES,
        ),
        (
            "remote.ts",
            REMOTE
                .replace("{ Row, Store }", "{ Row, Settings, Store, Users }")
                .replace(
                    "implements Store",
                    "implements Pick<Store, \"get\" | \"list\" | \"update\">",
                )
                + MORE_REMOTE,
        ),
        ("cached.ts", CACHED.to_owned()),
        ("names.ts", NAMES.to_owned()),
        ("good.ts", GOOD.to_owned()),
        ("label.ts", LABEL.replace("return \"\"", "return \"none\"")),
        ("good.test.ts", tests.concat()),
    ] {
        write(&repo.root, &file(name), &text)?;
    }
    // One real waste shows that the run is judged.
    let (said, end) = judged(&repo, &orders(&[OWNER_TWICE, TAKE]))?;
    assert_eq!(end, Some(Outcome::Failure), "{said}");
    let found: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("database-asked"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found.iter().all(|line| line.contains("orders.ts:10 ")),
        "{said}"
    );
    Ok(())
}
