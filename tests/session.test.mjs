import test from "node:test";
import assert from "node:assert/strict";
import { Session } from "../src/session.ts";
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
function setup(changes = {}) {
  const calls = { states: [], saved: [], closed: 0, picks: 0, enabled: [], errors: [] };
  const feed = {
    enable: (value) => { calls.enabled.push(value); return true; },
    close: () => calls.closed++,
    frame: async () => ({
      source: "Synthetic",
      stamp: 100,
      png: "frame",
      thumb: "thumb",
    }),
  };
  const session = new Session({
    pick: async () => { calls.picks++; return feed; },
    save: async (f) => calls.saved.push(f),
    status: (s) => calls.states.push(s),
    busy: () => {},
    error: (e) => calls.errors.push(e),
    ...changes,
  });
  return { calls, session, feed };
}
test("pause retains the track, discards a pending frame and resumes without a picker", async () => {
  const { calls, session, feed } = setup();
  let finish;
  const normal = feed.frame;
  feed.frame = () => new Promise(r => { finish = r; });
  await session.start(5);
  await flush();
  session.pause();
  finish({});
  await session.drain();
  await new Promise(r => setTimeout(r, 15));
  assert.equal(calls.saved.length, 0);
  assert.equal(calls.closed, 0);
  assert.equal(calls.states.at(-1), "paused");
  feed.frame = normal;
  session.resume();
  await new Promise(r => setTimeout(r, 15));
  session.release();
  assert.equal(calls.picks, 1);
  assert.deepEqual(calls.enabled, [false, true]);
  assert.ok(calls.saved.length >= 1);
  assert.equal(calls.closed, 1);
});

test("ending a paused source explains reselection and cannot resume", async () => {
  let end;
  const { session, calls, feed } = setup({pick: async ended => { end = ended; return feed; }});
  await session.start(30000);
  session.pause();
  end();
  session.resume();
  assert.equal(calls.states.at(-1), "idle");
  assert.match(calls.errors[0], /select a window/i);
  assert.equal(calls.saved.length, 0);
});

test("interrupted playback reports source loss once and ignores stale AbortError", async () => {
  let end, reject;
  const { session, calls, feed } = setup({pick: async ended => { end = ended; return feed; }});
  feed.frame = () => new Promise((_, fail) => { reject = fail; });
  await session.start(30000);
  await flush();
  end();
  reject(new DOMException("video.play() interrupted by pause()", "AbortError"));
  await session.drain();
  assert.equal(calls.errors.length, 1);
  assert.match(calls.errors[0], /select a window/i);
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
