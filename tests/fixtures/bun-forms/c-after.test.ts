import { expect, mock, test } from "bun:test";
import { atCall, atLoad } from "./label";

const early = atCall();
mock.module("./rate", () => ({ rate: () => "mock" }));

test("mock.module below an import is not lifted", () => {
  expect([atLoad, early]).toEqual(["real", "real"]);
});

test("mock.module below an import replaces a function for each later call", () => {
  expect(atCall()).toBe("mock");
});
