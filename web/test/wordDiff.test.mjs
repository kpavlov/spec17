import test from "node:test";
import assert from "node:assert/strict";
import { wordDiff } from "../src/lib/wordDiff.ts";

// [WEB-76]
test("a word diff keeps the common words and marks what was replaced, added or removed", () => {
  const side = (parts, not) => parts.filter((p) => p.k !== not).map((p) => p.t).join("");
  const parts = wordDiff("show the old file.", "show the new file, always.");
  assert.deepEqual(parts.map((p) => [p.k, p.t]), [["", "show the"], ["del", " old"], ["ins", " new"], ["", " file"], ["ins", ", always"], ["", "."]]);
  assert.equal(side(parts, "ins"), "show the old file.");
  assert.equal(side(parts, "del"), "show the new file, always.");
  assert.deepEqual(wordDiff("", "a b"), [{ k: "ins", t: "a b" }]);
  assert.deepEqual(wordDiff("a b", ""), [{ k: "del", t: "a b" }]);
});
