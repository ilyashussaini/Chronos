import test from "node:test";
import assert from "node:assert/strict";
import { Session } from "../src/session.ts";
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
function setup(changes = {}) {
  const calls = { states: [], saved: [], closed: 0, errors: [] };
  const feed = {
    close: () => calls.closed++,
    frame: async () => ({
      source: "Synthetic",
      stamp: 100,
      png: "frame",
      thumb: "thumb",
    }),
  };
  const session = new Session({
    pick: async () => feed,
    save: async (f) => calls.saved.push(f),
    status: (s) => calls.states.push(s),
    busy: () => {},
    error: (e) => calls.errors.push(e),
    ...changes,
  });
  return { calls, session, feed };
}
test("idle until started, samples the selected source, pause releases it", async () => {
  const { calls, session } = setup();
  assert.equal(calls.saved.length, 0);
  await session.start(30000);
  await flush();
  session.release("paused");
  assert.equal(calls.saved[0].source, "Synthetic");
  assert.equal(calls.closed, 1);
  assert.equal(calls.states.at(-1), "paused");
});
test("stop while the picker is outstanding releases a late selection", async () => {
  let resolve;
  const { session, calls, feed } = setup({
    pick: () => new Promise((r) => (resolve = r)),
  });
  const starting = session.start(30000);
  session.release();
  resolve(feed);
  await starting;
  assert.equal(calls.saved.length, 0);
  assert.equal(calls.closed, 1);
});
test("stop discards a frame still being encoded", async () => {
  let resolve;
  const { session, calls, feed } = setup();
  feed.frame = () => new Promise((r) => (resolve = r));
  await session.start(30000);
  await flush();
  session.release();
  resolve({});
  await session.drain();
  assert.equal(calls.saved.length, 0);
});
test("picker denial and OCR failure return to idle and surface errors", async () => {
  for (const override of [
    {
      pick: async () => {
        throw Error("denied");
      },
    },
    {
      save: async () => {
        throw Error("ocr");
      },
    },
  ]) {
    const { session, calls } = setup(override);
    await session.start(30000);
    await flush();
    assert.equal(calls.states.at(-1), "idle");
    assert.equal(calls.errors.length, 1);
  }
});
