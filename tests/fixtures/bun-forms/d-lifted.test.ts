import { expect, test, vi } from "bun:test";
import { atCall, atLoad } from "./label";

vi.mock("./rate", () => ({ rate: () => "mock" }));

test("vi.mock below an import is lifted above it", () => {
  expect([atLoad, atCall()]).toEqual(["mock", "mock"]);
});
