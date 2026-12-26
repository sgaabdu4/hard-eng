import { plugin } from "bun";
import { appendFileSync, readFileSync } from "node:fs";

const place = process.env.HARD_ENG_COUNT ?? "";
const root = process.env.HARD_ENG_ROOT ?? "";
const texts: Record<string, string> = JSON.parse(readFileSync(`${place}/texts.json`, "utf8"));
const project = JSON.parse(readFileSync(`${place}/project.json`, "utf8"));
const sources = new Set<string>(project.sources);
const asking = new Set<string>(project.asking);
const log = `${place}/log/${process.pid}.jsonl`;
const DEPTH = 40;
/** So many calls from one place can be a loop. */
const MANY = 3;
/** A helper that no project code called in so many calls is a step of the test itself. */
const SURE = 20;

plugin({
	name: "hard-eng-count",
	setup(build) {
		const names = Object.keys(texts).map((name) => name.replace(/[^\w/]/g, "\\$&"));
		if (names.length === 0) return;
		build.onLoad({ filter: new RegExp(`^(?:${names.join("|")})$`) }, ({ path }) => ({
			contents: texts[path] ?? readFileSync(path, "utf8"),
			loader: path.endsWith("x") ? "tsx" : "ts",
		}));
	},
});

let count = 0;
let unit = 0;
let at = "";
/** The file of the test that runs. */
let test = "";
let firsts = new Map<string, Error>();
let asked = new Map<number, number>();
const lastOf = new Map<number, number>();
const ids = new WeakMap<object, number>();
let objects = 0;

const write = (row: unknown) => appendFileSync(log, `${JSON.stringify(row)}\n`);

const stack = () => {
	const limit = Error.stackTraceLimit;
	Error.stackTraceLimit = DEPTH;
	const error = new Error();
	Error.stackTraceLimit = limit;
	return error;
};

/** The places in `files` on the stack, from the call outwards. */
const frames = (error: Error, files: Set<string>) =>
	(error.stack ?? "").split("\n").flatMap((line) => {
		const found = /\(?((?:\/|file:\/\/)[^()]*):(\d+):\d+\)?$/.exec(line);
		const file = found?.[1]?.replace(/^file:\/\//, "") ?? "";
		return files.has(file) ? [`${file.slice(root.length + 1)}:${found?.[2]}`] : [];
	});

const idOf = (value: object) => {
	const known = ids.get(value);
	if (known !== undefined) return known;
	objects += 1;
	ids.set(value, objects);
	return objects;
};

const shown = (value: unknown) => {
	try {
		const text = JSON.stringify(value, (_key, inner) => {
			if (typeof inner === "function") return `function#${idOf(inner)}`;
			return typeof inner === "bigint" ? `${inner}` : inner;
		});
		return text ?? "undefined";
	} catch {
		return `object#${idOf(value as object)}`;
	}
};

const next = (label: string) => {
	unit += 1;
	at = label;
	firsts = new Map();
	asked = new Map();
};

const seen = new Map<string, number>();

const rowIds = (value: unknown) => {
	const box = value as { rows?: unknown; documents?: unknown } | undefined;
	const rows = [value, box?.rows, box?.documents].find(Array.isArray) ?? [];
	return rows.flatMap((row: unknown) => {
		if (typeof row === "string") return [row];
		const one = row as { id?: unknown; $id?: unknown } | undefined;
		const id = one?.id ?? one?.$id;
		return typeof id === "string" ? [id] : [];
	});
};

Object.assign(globalThis, {
	__heStep(label: string) {
		test = label.slice(0, label.lastIndexOf(":"));
		next(label);
	},
	__heHelp(label: string) {
		const times = seen.get(label) ?? 0;
		if (times < 0) return;
		if (times < SURE) {
			const isCalled = frames(stack(), asking).length > 0;
			seen.set(label, isCalled ? -1 : times + 1);
			if (isCalled) return;
		}
		next(label);
	},
	__heAsk(site: number, method: string, values: unknown[]) {
		count += 1;
		lastOf.set(site, count);
		const args = values.map(shown);
		const now = stack();
		const key = `${method} ${args.join(" ")}`;
		const first = firsts.get(key);
		if (first === undefined) firsts.set(key, now);
		const times = (asked.get(site) ?? 0) + 1;
		asked.set(site, times);
		const isTold = first !== undefined || times === MANY;
		write({
			n: count,
			e: unit,
			t: at,
			s: site,
			a: args,
			...(isTold ? { w: test, f: frames(now, sources) } : {}),
			...(first === undefined ? {} : { g: frames(first, sources) }),
		});
		return values;
	},
	__heGot(site: number, value: unknown) {
		const number = lastOf.get(site);
		const got = (result: unknown) => write({ k: number, v: rowIds(result) });
		if (value instanceof Promise) value.then(got, () => {});
		else got(value);
		return value;
	},
});
