import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// The build inlines the script into index.html, where the HTML parser turns a raw NUL into U+FFFD: a NUL placeholder never matches again.
test("the markdown renderer uses no NUL placeholder", () => {
  assert.doesNotMatch(readFileSync(new URL("../src/lib/markdown.ts", import.meta.url), "utf8"), /\\u0000|\\x00|\x00/);
});
