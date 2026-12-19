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

// [WEB-81]
test("the ID shapes of the scanner link whole, look-alikes do not", () => {
  const html = inline("REQ_001, AC-1.2. and UTF-8");
  assert.match(html, /data-id="REQ_001"/);
  assert.match(html, /data-id="AC-1\.2">AC-1\.2<\/a>\./);
  assert.doesNotMatch(html, /data-id="UTF/);
});

// [WEB-81]
test("multipart look-alikes stay plain text", () => {
  assert.doesNotMatch(inline("CHECK-ISO-8601, X509-RSA-2048 and AES-GCM-256"), /data-id/);
  assert.match(inline("REQ-HTTP-2"), /data-id="REQ-HTTP-2"/);
});

// [WEB-81]
test("multi-part IDs link whole", () => {
  const html = inline("REQ-AUTH-01 and REQ_AUTH_02, PAY-CARD-VISA-3.");
  for (const id of ["REQ-AUTH-01", "REQ_AUTH_02", "PAY-CARD-VISA-3"]) assert.match(html, new RegExp(`data-id="${id}">${id}</a>`));
  assert.doesNotMatch(html, /data-id="AUTH-01"/);
});

test("a placeholder character in the source is kept and cannot stand in for a code span", () => {
  assert.equal(inline("`a\uE000` \uE0000\uE000 \uE0009\uE000"), "<code>a&#xE000;</code> &#xE000;0&#xE000; &#xE000;9&#xE000;");
});
