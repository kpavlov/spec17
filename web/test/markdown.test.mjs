import test from "node:test";
import assert from "node:assert/strict";
import { inline } from "../src/lib/markdown.ts";

// [WEB-04]
test("an ID inside a link's address stays part of the address", () => {
  const html = inline("see [the ticket](https://example.com/ABC-12) for XYZ-3");
  assert.match(html, /href="https:\/\/example\.com\/ABC-12"/);
  assert.match(html, /data-id="XYZ-3"/);
  assert.doesNotMatch(inline("[ABC-12](https://example.com)"), /data-id/);
});
