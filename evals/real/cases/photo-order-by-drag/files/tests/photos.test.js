import assert from "node:assert/strict";
import { test } from "node:test";
import { moved } from "../app/photos.js";

test("a photo moves up", () => assert.deepEqual(moved([1, 2, 3, 4], 3, 1), [1, 4, 2, 3]));
test("a photo moves down", () => assert.deepEqual(moved([1, 2, 3, 4], 0, 2), [2, 3, 1, 4]));
