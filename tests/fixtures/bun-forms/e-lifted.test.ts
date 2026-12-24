import { expect, jest, test } from "bun:test";
import { atCall, atLoad } from "./label";

jest.mock("./rate", () => ({ rate: () => "mock" }));

test("jest.mock below an import is lifted above it", () => {
  expect([atLoad, atCall()]).toEqual(["mock", "mock"]);
});
