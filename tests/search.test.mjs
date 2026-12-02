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

test("recognition uses captured text and omits toolbar and count lines", async () => {
  const { captureText } = await import("../src/search.ts");
  const hit = {
    source: "Selected tab",
    preview: "File Edit View\n83 characters\nObservatory field notes",
    snippet: "File Edit View\nThe telescope is ready.\nSurvey records follow.",
  };
  assert.deepEqual(captureText(hit, "telescope"), {
    title: "Observatory field notes",
    source: "Selected tab",
    excerpt: "The telescope is ready.",
  });
  assert.equal(
    captureText({ ...hit, source: "Notes – Notepad" }, "").title,
    "Notes – Notepad",
  );
  assert.equal(
    captureText({ ...hit, preview: "", snippet: "83 characters" }, "").excerpt,
    "",
  );
});

test("semantic excerpts prefer readable winning text even with no query words in common", async () => {
  const { captureText } = await import("../src/search.ts");
  const query = "battery-powered transportation";
  const body = "Electric vehicles use rechargeable cells to drive their motors.";
  const preview = "File Edit View\n> fs] x .\nWorkshop notes\nRoute planners schedule overnight charging.";
  const hit = { source: "Workshop notes", preview, cosine: 0.52, snippet: "> fs] x . " + body };
  assert.equal(captureText(hit, query).excerpt, body);
  assert.equal(captureText({ ...hit, snippet: "> fs] x ." }, query).excerpt,
    "Route planners schedule overnight charging.");
  assert.equal(captureText({ ...hit, preview: "File Edit View\n83 characters", snippet: "> fs] x ." }, query).excerpt, "");
});
