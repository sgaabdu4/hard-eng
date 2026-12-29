import { afterAll } from "bun:test";
import { codeCoverageForFile } from "bun:jsc";
import * as programs from "node:child_process";
import * as disk from "node:fs";
import * as later from "node:fs/promises";
import { Session } from "node:inspector";
import { syncBuiltinESMExports } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const PLACE = "HARD_ENG_PLACE";
const ROOTS = ["HARD_ENG_ROOT/", "HARD_ENG_REAL_ROOT/"];
const { stringify } = JSON;
const { readFileSync, writeFileSync } = disk;
const { native: real } = disk.realpathSync;
const { keys } = Object;
const loaded = require.cache;
const test = Bun.main;
const name = `${PLACE}/${Bun.hash(test)}.json`;
const mark = Symbol.for("hard-eng-ran");
const isShared = Reflect.has(globalThis, mark);
Reflect.set(globalThis, mark, true);
// Bun keeps the code of a file for the next test of the worker, and the counts of this one with it.
const before = `${PLACE}/${process.pid}.txt`;
try {
  for (const file of readFileSync(before, "utf8").split("\n"))
    if (!Reflect.has(loaded, file)) delete loaded[file];
} catch {
  // This is the first test of the worker.
}
// Code of these can have run before the count starts.
const early = new Set(keys(loaded));
/** The files and folders that the test opened or asked for, the folders that it copied, and those that it listed in depth. */
const reads = new Set<string>();
const trees = new Set<string>();
const walks = new Set<string>();
let isStarted = false;
let isQuoting = false;

function isOwn(path: string): boolean {
  return ROOTS.some((root) => `${path}/`.startsWith(root));
}

function note(name: string, given: unknown, options?: unknown): void {
  const isPath = typeof given === "string" || given instanceof URL || given instanceof Uint8Array;
  if (!isPath) return;
  const isDeep =
    typeof options === "object" && options !== null && Reflect.get(options, "recursive") === true;
  const listed = isDeep && /dir/.test(name) ? walks : reads;
  const found = name.startsWith("cp") ? trees : listed;
  try {
    const path = resolve(given instanceof URL ? fileURLToPath(given) : given.toString());
    const own = [path];
    try {
      own.push(real(path));
    } catch {
      // Nothing stands there.
    }
    for (const one of own) if (isOwn(one)) found.add(one);
  } catch {
    // The call itself refuses it.
  }
}

function listen(
  module: object,
  hear: (name: string, given: unknown, options: unknown) => void,
  names = /^[a-z]/,
): void {
  for (const [name, call] of Object.entries(module)) {
    if (typeof call !== "function" || !names.test(name)) continue;
    const heard = function (this: unknown, ...given: unknown[]): unknown {
      hear(name, given[0], given[1]);
      return Reflect.apply(call, this, given);
    };
    Object.defineProperties(heard, Object.getOwnPropertyDescriptors(call));
    for (const key of ["native", promisify.custom]) {
      const other: unknown = Reflect.get(call, key);
      if (typeof other !== "function") continue;
      const value = function (this: unknown, ...given: unknown[]): unknown {
        hear(name, given[0], given[1]);
        return Reflect.apply(other, this, given);
      };
      Object.defineProperty(heard, key, { ...Object.getOwnPropertyDescriptor(call, key), value });
    }
    Reflect.set(module, name, heard);
  }
}

function start(): void {
  isStarted = true;
}

for (const module of [disk.default, later.default]) {
  listen(module, (name, given, options) =>
    name.startsWith("glob") ? start() : note(name, given, options),
  );
}
listen(programs.default, start);
syncBuiltinESMExports();
listen(Bun, note, /^(?:file|mmap|write)$/);
listen(Bun, start, /^spawn/);

for (const holder of [globalThis, Bun]) {
  listen(
    holder,
    (_, given) => {
      const place = given instanceof Request ? given.url : String(given);
      if (/^file:/i.test(place)) note("fetch", new URL(place));
    },
    /^fetch$/,
  );
}

const scans = Bun.Glob.prototype;
const patterns = new WeakMap<object, unknown>();
Reflect.set(
  Bun,
  "Glob",
  new Proxy(Bun.Glob, {
    construct(target, given, made) {
      const glob = Reflect.construct(target, given, made);
      patterns.set(glob, given[0]);
      return glob;
    },
  }),
);
for (const name of ["scan", "scanSync"] as const) {
  const scan = scans[name];
  Reflect.set(
    scans,
    name,
    function (this: Bun.Glob, given?: string | Bun.GlobScanOptions): unknown {
      const pattern = patterns.get(this);
      // Such a pattern leaves the folder that it starts from.
      if (typeof pattern !== "string" || /^\/|\.\./.test(pattern)) start();
      note("dir", (typeof given === "string" ? given : given?.cwd) ?? ".", { recursive: true });
      return Reflect.apply(scan, this, [given]);
    },
  );
}

const quote = Function.prototype.toString;
function said(this: unknown): string {
  const text: string = Reflect.apply(quote, this === said ? quote : this, []);
  if (text.includes("[native code]")) return text;
  const places = String(new Error("Who asks").stack).split("\n").slice(2);
  // A library asks for the text of its own functions very often.
  if (!places.find((place) => place.includes("/"))?.includes("/node_modules/")) isQuoting = true;
  return text;
}
Object.defineProperties(said, Object.getOwnPropertyDescriptors(quote));
Reflect.set(Function.prototype, "toString", said);

const session = new Session();
session.connect();
session.post("Profiler.enable");
session.post("Profiler.startPreciseCoverage", { callCount: true, detailed: true });

function cover(file: string): string | null {
  try {
    const said = codeCoverageForFile(file);
    return said.slice(said.lastIndexOf("|") + 1).trim();
  } catch {
    return null;
  }
}

type Place = [first: number, last: number, isCalled: boolean];

/** For each file the place of each of its functions in the code that ran, and whether it was called. */
function called(): Promise<Map<string, Map<string, Place>>> {
  return new Promise((resolve) => {
    session.post("Profiler.takePreciseCoverage", (_, said) => {
      const found = new Map<string, Map<string, Place>>();
      for (const { url, functions } of said?.result ?? []) {
        if (!url.startsWith("file:///") || url.includes("/node_modules/")) continue;
        const file = fileURLToPath(url);
        // The same file can stand here once more for an earlier test of this worker that is still in memory.
        const places = found.get(file) ?? new Map<string, Place>();
        for (const { ranges } of functions) {
          const { startOffset: first = 0, endOffset: last = 0, count = 1 } = ranges[0] ?? {};
          const key = `${first} ${last}`;
          places.set(key, [first, last, count !== 0 || places.get(key)?.[2] === true]);
        }
        found.set(file, places);
      }
      resolve(found);
    });
  });
}

function placesOf(file: string, places: Map<string, Place> | undefined): Place[] | null {
  return places && !early.has(file) ? [...places.values()] : null;
}

afterAll(async () => {
  try {
    const functions = await called();
    // One that threw while it loaded is in no list, and its code still ran.
    const ran = [...functions].filter(([, places]) =>
      [...places.values()].some(([, , isCalled]) => isCalled),
    );
    const all = new Set([...keys(loaded), ...ran.map(([file]) => file)]);
    const files = [...all].filter(
      (file) => file.startsWith("/") && !file.includes("/node_modules/"),
    );
    const said = files.map((file) => [file, cover(file), placesOf(file, functions.get(file))]);
    const seen = { reads: [...reads], trees: [...trees], walks: [...walks], early: [...early] };
    writeFileSync(before, files.filter(isOwn).join("\n"));
    // The run fails for this, and no report names the test.
    if (process.exitCode) return;
    writeFileSync(name, stringify({ test, isShared, isStarted, isQuoting, files: said, ...seen }));
  } catch {
    // Without a record the test runs again next time.
  }
});
