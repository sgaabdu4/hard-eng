import { expect, mock, test } from "bun:test";

mock.module("./rate", () => ({ rate: () => "mock" }));

import { atCall, atLoad } from "./label";

test("mock.module above an import is not lifted: the import loads the real module first", () => {
  expect(atLoad).toBe("real");
});

test("mock.module replaces a function for each later call of an importer", () => {
  expect(atCall()).toBe("mock");
});
