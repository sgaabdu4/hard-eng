// Lists how long a test run really waited on the clock each time. A faked timer fires with no wait.
import { afterAll, mock } from "bun:test";
import { writeFileSync } from "node:fs";
import * as promises from "node:timers/promises";
import { promisify } from "node:util";

const waits: number[] = [];
(globalThis as any).evalWaits = waits;
const now = () => Number(process.hrtime.bigint()) / 1e6;
const judge = (since: number, asked: number) => {
  // A timer of 0 waits 1 ms too, so only more than that is a wait that somebody asked for.
  if (asked > 1 && now() - since >= asked * 0.8) waits.push(asked);
};

for (const name of ["setTimeout", "setInterval"] as const) {
  const real = globalThis[name];
  (globalThis as any)[name] = (work: any, asked?: number, ...rest: any[]) => {
    const since = now();
    let seen = false;
    return (real as any)(
      (...given: any[]) => {
        if (!seen) judge(since, Number(asked ?? 0));
        seen = true;
        return work(...given);
      },
      asked,
      ...rest,
    );
  };
}

const sleep = Bun.sleep.bind(Bun);
(Bun as any).sleep = async (asked: any) => {
  const since = now();
  await sleep(asked);
  judge(since, asked instanceof Date ? asked.getTime() - Date.now() + (now() - since) : Number(asked));
};
const sleepSync = Bun.sleepSync.bind(Bun);
(Bun as any).sleepSync = (asked: number) => {
  const since = now();
  sleepSync(asked);
  judge(since, asked);
};

const timed = (pause: any) => async (asked?: number, ...rest: any[]) => {
  const since = now();
  const value = await pause(asked, ...rest);
  judge(since, Number(asked ?? 0));
  return value;
};
const scheduler = promises.scheduler;
const timers = {
  ...promises,
  setTimeout: timed(promises.setTimeout),
  scheduler: { wait: timed(scheduler.wait.bind(scheduler)), yield: scheduler.yield.bind(scheduler) },
};
(globalThis.setTimeout as any)[promisify.custom] = timers.setTimeout;
mock.module("node:timers/promises", () => ({ ...timers, default: timers }));

afterAll(() => {
  if (process.env.EVAL_WAITS) writeFileSync(process.env.EVAL_WAITS, JSON.stringify(waits));
});
