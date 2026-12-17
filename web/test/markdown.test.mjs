import test from "node:test";
import assert from "node:assert/strict";
import { inline, NOT_ID } from "../src/lib/markdown.ts";

// [WEB-04]
test("an ID inside a link's address stays part of the address", () => {
  const html = inline("see [the ticket](https://example.com/ABC-12) for XYZ-3");
  assert.match(html, /href="https:\/\/example\.com\/ABC-12"/);
  assert.match(html, /data-id="XYZ-3"/);
  assert.doesNotMatch(inline("[ABC-12](https://example.com)"), /data-id/);
});

// [WEB-81]
test("the ID shapes of the scanner link whole, look-alikes do not", () => {
  const html = inline("REQ_001, AC-1.2. and UTF-8");
  assert.match(html, /data-id="REQ_001"/);
  assert.match(html, /data-id="AC-1\.2">AC-1\.2<\/a>\./);
  assert.doesNotMatch(html, /data-id="UTF/);
});

// [WEB-81]
test("multi-part IDs link whole", () => {
  const html = inline("REQ-AUTH-01 and REQ_AUTH_02, PAY-CARD-VISA-3.");
  for (const id of ["REQ-AUTH-01", "REQ_AUTH_02", "PAY-CARD-VISA-3"]) assert.match(html, new RegExp(`data-id="${id}">${id}</a>`));
  assert.doesNotMatch(html, /data-id="AUTH-01"/);
});

// [WEB-81]
test("the look-alike list matches the scanner's", async () => {
  const { readFileSync } = await import("node:fs");
  const toml = readFileSync(new URL("../../core/resources/spec_format.toml", import.meta.url), "utf8");
  const list = [...toml.match(/^not_id = \[([\s\S]*?)^\]/m)[1].matchAll(/'([^']+)'/g)].map((m) => m[1]);
  assert.equal(NOT_ID.source, `^(?:${list.join("|")})$`);
});
