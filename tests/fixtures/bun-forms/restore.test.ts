import { afterEach, expect, mock, spyOn, test } from "bun:test";
import { atCall } from "./label";
import * as source from "./rate";

afterEach(() => mock.restore());

test("mockRestore puts a method back", () => {
  const shop = { open: () => "real" };
  const spy = spyOn(shop, "open").mockReturnValue("mock");
  expect(shop.open()).toBe("mock");
  spy.mockRestore();
  expect(shop.open()).toBe("real");
});

test("mock.restore puts an export back for each importer", () => {
  spyOn(source, "rate").mockReturnValue("mock");
  expect(atCall()).toBe("mock");
  mock.restore();
  expect(atCall()).toBe("real");
});

test("mock.restore does not put a module of mock.module back", () => {
  mock.module("./rate", () => ({ rate: () => "mock" }));
  mock.restore();
  expect(atCall()).toBe("mock");
});
