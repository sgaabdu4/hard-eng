import { afterEach, expect, jest, setSystemTime, test } from "bun:test";

afterEach(() => {
  jest.useRealTimers();
  setSystemTime();
});

test("a fake timer fires at its time and moves the clock", () => {
  jest.useFakeTimers({ now: new Date("2020-01-01T00:00:00Z") });
  const calls: string[] = [];
  setTimeout(() => calls.push(new Date().toISOString()), 1000);
  jest.advanceTimersByTime(999);
  expect(calls).toEqual([]);
  jest.advanceTimersByTime(1);
  expect(calls).toEqual(["2020-01-01T00:00:01.000Z"]);
});

test("a promise goes on while the timers are fake", async () => {
  jest.useFakeTimers();
  expect(await Promise.resolve("done")).toBe("done");
});

test("the real clock is back after useRealTimers and setSystemTime", () => {
  setSystemTime(new Date("2020-01-01T00:00:00Z"));
  expect(new Date().getUTCFullYear()).toBe(2020);
  setSystemTime();
  expect(new Date().getUTCFullYear()).toBeGreaterThan(2020);
});
