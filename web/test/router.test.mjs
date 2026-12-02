import test from "node:test";
import assert from "node:assert/strict";
import { format, parse } from "../src/lib/router.ts";

// [WEB-77]
test("a requirement opened as a diff keeps the compared scope in its URL", () => {
  const url = format({ tab: "requirements", id: "WEB-1", diff: "1", commit: "abc1234", staged: undefined });
  assert.equal(url, "/requirements/WEB-1?commit=abc1234&diff=1");
  const back = parse(new URL(url, "http://x"));
  assert.deepEqual([back.tab, back.id, back.diff, back.commit], ["requirements", "WEB-1", "1", "abc1234"]);
});
