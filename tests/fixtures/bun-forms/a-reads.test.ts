import { expect, test } from "bun:test";
import { atCall, atLoad } from "./label";

test("a test file before the files with mocks gets the real module", () => {
  expect([atLoad, atCall()]).toEqual(["real", "real"]);
});
