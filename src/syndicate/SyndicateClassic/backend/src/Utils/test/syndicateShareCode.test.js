import assert from "node:assert/strict";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { createRequire } from "node:module";
import { SOCKET_PREFIX, hasSocketPrefix, socketLineKey } from "../syndicateDirect.js";

const playlists = createRequire(import.meta.url)("../../../Matchmaker/playlists.cjs");
const key = "0123456789abcdef0123456789abcdef";
const runtime = (saved) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "share-code-"));
  if (saved) fs.writeFileSync(path.join(dir, "remote-host.json"), JSON.stringify(saved));
  return dir;
};

test("the chat relay reads back the join key a guest sends", () => {
  assert.equal(socketLineKey(SOCKET_PREFIX + key), key);
  assert.equal(socketLineKey(key), "");
});

test("the chat relay recognises a tagged connection, also when it arrives in pieces", () => {
  const line = Buffer.from(SOCKET_PREFIX + key + "\n");
  for (let size = 1; size <= line.length; size++) assert.ok(hasSocketPrefix(line.subarray(0, size)));
  assert.ok(!hasSocketPrefix(Buffer.from("GET / HTTP/1.1\r\n")));
  assert.ok(!hasSocketPrefix(Buffer.from("SYNDIC@TE " + key)));
});

test("a queued share-code guest sends the join key to the host", async (t) => {
  const seen = [];
  const host = http.createServer((req, res) => {
    seen.push(req.headers["x-tilted-direct"]);
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ ready: true, mode: "solo", build: "14.40" }));
  });
  // Guests always call port 3552, so the test needs it free: a running LAN bridge or a second test run holds it.
  const failure = await new Promise((resolve) => host.once("error", resolve).listen(3552, "127.0.0.1", resolve));
  if (failure?.code === "EADDRINUSE") return t.skip("port 3552 is in use (LAN bridge or another test run)");
  assert.ifError(failure);
  try {
    const dir = runtime({ host: "127.0.0.1", key });
    const ticket = playlists.reserveRemote("solo", "guest", "127.0.0.1", "f".repeat(32), dir, "14.40");
    assert.equal(await playlists.ticketReady(ticket.id, dir), true);
    await playlists.releaseTicket(ticket.id, false, dir);
    assert.deepEqual(seen, [key, key]);
  } finally {
    host.close();
  }
});

test("Radmin and LAN joins have no key and send no header", () => {
  assert.deepEqual(playlists.guestKeyHeader(runtime({ host: "26.1.2.3" })), {});
  assert.deepEqual(playlists.guestKeyHeader(runtime()), {});
});

test("50v50 can be joined on both builds that can host it", () => {
  const join = (build) => playlists.reserveRemote("50v50", "guest", "26.1.2.3", "f".repeat(32), runtime(), build);
  assert.equal(join("4.5").mode, "50v50");
  assert.equal(join("10.40").mode, "50v50");
  assert.throws(() => join("14.40"));
});
