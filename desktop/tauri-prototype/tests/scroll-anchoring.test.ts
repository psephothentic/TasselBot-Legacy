import assert from "node:assert/strict";
import test from "node:test";
import { isNearTranscriptEnd, restoredTranscriptScrollTop } from "../src/state/scrollAnchoring.ts";

test("initial conversation opens at the bottom while revisits restore their saved offset", () => {
  assert.equal(restoredTranscriptScrollTop(undefined, 1200, 500), 700);
  assert.equal(restoredTranscriptScrollTop(180, 1200, 500), 180);
  assert.equal(restoredTranscriptScrollTop(900, 1200, 500), 700);
});

test("scroll anchoring sticks only when the reader was already at the transcript end", () => {
  assert.equal(isNearTranscriptEnd(1200, 700, 500), true);
  assert.equal(isNearTranscriptEnd(1200, 661, 500), true);
  assert.equal(isNearTranscriptEnd(1200, 640, 500), false);
  assert.equal(isNearTranscriptEnd(1200, 0, 500), false);
});
