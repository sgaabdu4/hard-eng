import { expect, jest, test } from "bun:test";
import { greeting } from "./greeting";

jest.mock("./user", () => ({ userName: () => "mocked" }));

test("a hoisted module mock replaces the module before an import reads it", () => {
  expect(greeting).toBe("hello mocked");
});

test("fake timers run a delayed call without a wait", () => {
  jest.useFakeTimers();
  const late = jest.fn();
  setTimeout(late, 60_000);
  expect(late).not.toHaveBeenCalled();
  jest.advanceTimersByTime(60_000);
  expect(late).toHaveBeenCalledTimes(1);
  jest.useRealTimers();
});

test("a snapshot matches the committed one", () => {
  expect({ greeting, items: [1, 2] }).toMatchSnapshot();
});
