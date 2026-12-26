import { plugin } from "bun";
import { afterAll, beforeEach } from "bun:test";
import { appendFileSync, readFileSync } from "node:fs";

const place = process.env.HARD_ENG_COUNT ?? "";
const root = process.env.HARD_ENG_ROOT ?? "";
const texts: Record<string, string> = JSON.parse(readFileSync(`${place}/texts.json`, "utf8"));
const project = JSON.parse(readFileSync(`${place}/project.json`, "utf8"));
const sources = new Set<string>(project.sources);
const asking = new Set<string>(project.asking);
// Bun loads this file once more for each test file, in the same process.
const log = `${place}/log/${crypto.randomUUID()}.jsonl`;
const DEPTH = 40;
/** So many calls from one place can be a loop. */
const MANY = 3;
/** A helper that no project code called in so many calls is a step of the test itself. */
const SURE = 20;
const TOLD_AT_ONCE = 500;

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
/** The calls that began and did not hand back their promise yet, outer ones first. */
let open: { site: number; number: number }[] = [];
const receivers = new Map<number, number>();
const ids = new WeakMap<object, number>();
let objects = 0;

let rows: string[] = [];

const save = () => {
  if (rows.length > 0) appendFileSync(log, `${rows.join("\n")}\n`);
  rows = [];
};

const write = (row: unknown) => {
  rows.push(JSON.stringify(row));
  if (rows.length >= TOLD_AT_ONCE) save();
};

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

/** Only an object of a class can keep what it holds to itself. */
const isPlain = (value: unknown) => {
  if (typeof value !== "object" || value === null) return undefined;
  const above = Object.getPrototypeOf(value);
  return Array.isArray(value) || above === null || above === Object.prototype;
};

const shown = (value: unknown) => {
  try {
    const text = JSON.stringify(value, (_key, inner) => {
      if (typeof inner === "function") return `function#${idOf(inner)}`;
      if (typeof inner === "bigint" || inner instanceof RegExp) return `${inner}`;
      if (inner instanceof Set) return { Set: [...inner] };
      if (inner instanceof Map) return { Map: [...inner] };
      const isHidden = isPlain(inner) === false && Object.keys(inner).length === 0;
      return isHidden ? `object#${idOf(inner)}` : inner;
    });
    return text ?? "undefined";
  } catch {
    return typeof value === "object" && value !== null
      ? `object#${idOf(value)}`
      : `${typeof value}`;
  }
};

const next = (label: string) => {
  unit += 1;
  at = label;
  firsts = new Map();
  asked = new Map();
};

/** Since the last step of a test, so that the order of the test files changes nothing. */
const seen = new Map<string, number>();

const field = (value: unknown, name: string): unknown =>
  typeof value === "object" && value !== null ? Reflect.get(value, name) : undefined;

const rowIds = (value: unknown) => {
  const rows = [value, field(value, "rows"), field(value, "documents")].find(Array.isArray) ?? [];
  return rows.flatMap((row: unknown) => {
    const id = typeof row === "string" ? row : (field(row, "id") ?? field(row, "$id"));
    return typeof id === "string" ? [id] : [];
  });
};

afterAll(save);

// Without a step of its own a test is no single request, so its calls are left out.
beforeEach(() => {
  test = "";
  open = [];
  next("!");
});

const help = (label: string) => {
  const times = seen.get(label) ?? 0;
  if (times < 0) return;
  if (times < SURE) {
    const isCalled = frames(stack(), asking).length > 0;
    seen.set(label, isCalled ? -1 : times + 1);
    if (isCalled) return;
  }
  next(label);
};

Object.assign(globalThis, {
  __heStep(label: string) {
    test = label.slice(0, label.lastIndexOf(":"));
    seen.clear();
    open = [];
    next(label);
  },
  __heHelp: help,
  __heAfter(isTest: boolean, label: string, value: unknown) {
    if (isTest) next(label);
    else help(label);
    return value;
  },
  __heOn(site: number, receiver: unknown) {
    const isObject = typeof receiver === "object" && receiver !== null;
    receivers.set(site, isObject ? idOf(receiver) : 0);
    return receiver;
  },
  __heChange(site: number) {
    count += 1;
    open.push({ site, number: count });
    write({ n: count, e: unit, t: at, s: site, a: [] });
    return site;
  },
  __heAsk(site: number, method: string, values: unknown[]) {
    count += 1;
    const outer = open.at(-1)?.number;
    open.push({ site, number: count });
    const args = values.map(shown);
    const now = stack();
    const key = `${receivers.get(site)} ${method} ${args.join(" ")}`;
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
      o: receivers.get(site) ?? 0,
      ...(outer === undefined ? {} : { p: outer }),
      ...(isTold ? { w: test, f: frames(now, sources) } : {}),
      ...(first === undefined ? {} : { g: frames(first, sources) }),
    });
    return values;
  },
  __heGot(site: number, value: unknown) {
    const place = open.findLastIndex((one) => one.site === site);
    const number = open[place]?.number;
    if (number === undefined) return value;
    open = open.slice(0, place);
    const got = (result: unknown) => write({ k: number, v: rowIds(result) });
    if (!(value instanceof Promise)) {
      got(value);
      return value;
    }
    // A promise of a class of its own can do more, so it stays as it is, and nothing is known about its answer.
    const isBare = Object.getPrototypeOf(value) === Promise.prototype;
    if (!isBare || Reflect.ownKeys(value).length > 0) return value;
    // A listener beside this one would hide a failure that nobody waits for.
    return value.then(
      (result) => {
        got(result);
        return result;
      },
      (error) => {
        write({ k: number, x: true });
        throw error;
      },
    );
  },
});
