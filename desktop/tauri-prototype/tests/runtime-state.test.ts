import assert from "node:assert/strict";
import test from "node:test";
import { avatarPresentation, avatarString, teammateActivity } from "../src/runtime/contracts.ts";
import { TASSEL_SHAPE_FOR_AVATAR } from "../src/components/teammates/avatarAdapter.ts";
import { isCurrentSelection, mergeMessagesByRevision, reconcileConversationPage } from "../src/runtime/messageState.ts";
import type { MessageRecord } from "../src/runtime/contracts.ts";

function record(overrides: Partial<MessageRecord> = {}): MessageRecord {
  return {
    id: "m1", conversation_id: "c1", position: 1, role: "assistant", parts: [{ type: "text", text: "first" }],
    status: "streaming", input_id: "u1", replaces_id: null, revision: 1, attribution: null, error: null,
    created_at: "2026-01-01T00:00:00Z", ...overrides,
  };
}

test("message updates keep the greatest persisted revision and preserve explicit lineage", () => {
  const earlier = record();
  const later = record({ revision: 3, status: "completed", parts: [{ type: "text", text: "finished" }] });
  const stale = record({ revision: 2, parts: [{ type: "text", text: "stale partial" }] });
  const replacement = record({ id: "m2", position: 2, revision: 1, replaces_id: "m1", parts: [{ type: "text", text: "retry response" }] });
  assert.deepEqual(mergeMessagesByRevision([earlier, later], [stale, replacement]), [later, replacement]);
});

test("pagination merges by stable message identity and restores chronological order", () => {
  const newest = record({ id: "m3", position: 3 });
  const middle = record({ id: "m2", position: 2 });
  const oldest = record({ id: "m1", position: 1 });
  assert.deepEqual(mergeMessagesByRevision([newest], [middle, oldest]).map((item) => item.id), ["m1", "m2", "m3"]);
});

test("authoritative refresh removes stale page records while retaining older pages from the same runtime", () => {
  const old = record({ id: "m1", position: 1, revision: 1 });
  const staleCached = record({ id: "m2", position: 2, revision: 1, parts: [{ type: "text", text: "stale" }] });
  const newest = record({ id: "m2", position: 2, revision: 2, parts: [{ type: "text", text: "authoritative" }] });
  const orphan = record({ id: "m9", position: 9, revision: 1 });
  assert.deepEqual(reconcileConversationPage([old, staleCached, orphan], [newest], true, false).map((item) => item.id), ["m1", "m2"]);
  assert.equal(reconcileConversationPage([old, staleCached], [newest], true, true).length, 1);
  assert.deepEqual(reconcileConversationPage([newest], [old], true, false, true).map((item) => item.id), ["m1", "m2"]);
});

test("runtime restart during pagination replaces the old instance instead of merging its cached messages", () => {
  const oldInstance = [record({ id: "old-1", position: 1 }), record({ id: "old-2", position: 2 })];
  const restartedPage = [record({ id: "new-3", position: 3 })];
  assert.deepEqual(reconcileConversationPage(oldInstance, restartedPage, true, true, true), restartedPage);
});

test("responses from an old selection epoch or another conversation cannot update the current transcript", () => {
  assert.equal(isCurrentSelection(4, 4, "c1", "c1"), true);
  assert.equal(isCurrentSelection(3, 4, "c1", "c1"), false);
  assert.equal(isCurrentSelection(4, 4, "c1", "c2"), false);
  assert.equal(isCurrentSelection(4, 4, "c1", null), false);
});

test("avatar customization round-trips the current silhouette and approved palette values", () => {
  const avatar = avatarString("triangle", "#EC712D");
  assert.equal(avatar, "compass.drawing");
  assert.deepEqual(avatarPresentation(avatar), { shape: "triangle", color: "#EC712D", tone: "orange-red" });
  assert.equal(avatarString("orb", "#EA4245"), "person.crop.circle", "the runtime only persists its supported avatar IDs");
  assert.deepEqual(avatarPresentation("person.crop.circle"), { shape: "orb", color: "#895CF5", tone: "purple" });
  assert.deepEqual(avatarPresentation("leaf"), { shape: "drop", color: "#5BC67A", tone: "green" });
});

test("all durable avatar identities map to distinct authored Old Tassel silhouettes", () => {
  const mapped = Object.values(TASSEL_SHAPE_FOR_AVATAR);
  assert.equal(mapped.length, 7);
  assert.equal(new Set(mapped).size, mapped.length);
  assert.equal(TASSEL_SHAPE_FOR_AVATAR.orb, "halo");
  assert.equal(TASSEL_SHAPE_FOR_AVATAR.drop, "leaf");
  assert.equal(TASSEL_SHAPE_FOR_AVATAR.triangle, "solstice");
});

test("teammate activity is derived from runtime state only", () => {
  const base = { id: "t1", profile: { name: "T", role: "R", description: "", instructions: "", avatar: "leaf", marker_enabled: false }, archived: false, generating: false, active_objectives: 0 };
  assert.equal(teammateActivity(base), "idle");
  assert.equal(teammateActivity({ ...base, generating: true }), "thinking");
  assert.equal(teammateActivity({ ...base, generating: true }, "A partial response"), "speaking");
  assert.equal(teammateActivity({ ...base, active_objectives: 1 }), "working");
  assert.equal(teammateActivity({ ...base, archived: true }), "offline");
});
