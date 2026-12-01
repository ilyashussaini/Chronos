import test from "node:test";
import assert from "node:assert/strict";
import { highlightParts, sourceName } from "../src/search.ts";

test("recognizable labels survive and opaque track IDs use only known types", () => {
  assert.equal(sourceName("Observatory – Notepad"), "Observatory – Notepad");
  assert.equal(sourceName("screen:0:0"), "Selected display");
  assert.equal(sourceName("window:821:0"), "Selected window");
  assert.equal(
    sourceName("web-contents-media-stream://opaque", "browser"),
    "Selected tab",
  );
  assert.equal(sourceName(""), "Selected source");
});
test("snippets highlight literal Unicode words and preserve surrounding OCR", () => {
  assert.deepEqual(highlightParts("<text> Café; category cat", "café cat.*"), [
    "<text> ",
    "Café",
    "; category ",
    "cat",
    "",
  ]);
});
