// Regression tests for the backend fixes of the December 2026 audit. They call the real routes and commands with
// the database replaced, so no MongoDB, game or Discord connection is needed.
import assert from "node:assert/strict";
import test, { after, before, mock } from "node:test";
import axios from "axios";
import express from "express";
import jwt from "jsonwebtoken";
import User from "../../User/Mongodb/Schema/user.js";
import Friends from "../../User/Mongodb/Schema/friends.js";
import Profile from "../../User/Mongodb/Schema/profiles.js";
import partyRoutes from "../../Routes/party.js";
import userRoutes from "../../Routes/user.js";
import fortniteRoutes from "../../Routes/Fortnite.js";
import { execute as ban } from "../../discord/commands/admin/Ban.js";
import { execute as unban } from "../../discord/commands/admin/Unban.js";
import { pickDailyQuests } from "../syndicateDailyPick.js";
import { loadChallengeData } from "../syndicateSeasonChallenges.js";

const PARTY = "/party/api/v1/Fortnite";
let server;
let base;

function tokenFor(accountId) {
  const raw = jwt.sign({ sub: accountId, creation_date: new Date(), hours_expire: 1 }, global.JWT_SECRET);
  const token = `eg1~${raw}`;
  if (!global.accessTokens.some((entry) => entry.accountId === accountId)) global.accessTokens.push({ accountId, token });
  return global.accessTokens.find((entry) => entry.accountId === accountId).token;
}

function call(method, url, accountId, body) {
  return fetch(base + url, {
    method,
    headers: { "Content-Type": "application/json", Authorization: `bearer ${tokenFor(accountId)}` },
    body: body && JSON.stringify(body),
  });
}

// Registers a connected chat client and returns the notifications it receives.
function listen(accountId) {
  const received = [];
  global.Clients.push({
    accountId,
    jid: accountId,
    client: { close: () => {}, send: (xml) => received.push(JSON.parse(/<body>(.*)<\/body>/s.exec(xml)[1].replaceAll("&quot;", '"'))) },
  });
  return received;
}

const lean = (value) => ({ lean: async () => value });

before(async () => {
  global.JWT_SECRET = "test";
  global.accessTokens = [];
  global.refreshTokens = [];
  global.clientTokens = [];
  global.Clients = [];
  process.env.BACKEND_NAME ||= "Athena"; // the Discord replies need a footer text
  mock.method(User, "findOne", ({ accountId }) => lean({ accountId, username: accountId, banned: false }));
  mock.method(User.collection, "findOne", async () => null);
  mock.method(Friends, "findOne", () => lean(null));
  mock.method(axios, "post", async () => ({}));
  const app = express().use(express.json(), partyRoutes, userRoutes, fortniteRoutes);
  await new Promise((resolve) => { server = app.listen(0, "127.0.0.1", resolve); });
  base = `http://127.0.0.1:${server.address().port}`;
});

after(() => {
  mock.restoreAll();
  server.closeAllConnections();
  server.close();
});

test("repeating an invite replaces that invite and no other", async () => {
  global.parties.p1 = {
    id: "p1", config: {}, meta: {}, members: [{ account_id: "host", role: "CAPTAIN" }],
    invites: [
      { sent_to: "other", sent_by: "host" },
      { sent_to: "guest", sent_by: "host" },
    ],
  };
  assert.equal((await call("POST", `${PARTY}/parties/p1/invites/guest`, "host", {})).status, 204);
  assert.deepEqual(global.parties.p1.invites.map((invite) => invite.sent_to), ["other", "guest"]);
});

test("removing a ping leaves the pings of other players alone", async () => {
  await call("POST", `${PARTY}/user/other/pings/host`, "host", {});
  await call("POST", `${PARTY}/user/guest/pings/host`, "host", {});
  assert.equal((await call("DELETE", `${PARTY}/user/guest/pings/host`, "guest")).status, 204);
  const pingsOf = async (id) => (await (await call("GET", `${PARTY}/user/${id}`, id)).json()).pings.length;
  assert.equal(await pingsOf("other"), 1);
  assert.equal(await pingsOf("guest"), 0);
});

for (const assignments of [false, true]) {
  test(`members hear about the new captain ${assignments ? "with" : "without"} squad assignments`, async () => {
    const meta = assignments
      ? { "Default:RawSquadAssignments_j": JSON.stringify({ RawSquadAssignments: [{ memberId: "host" }, { memberId: "guest" }] }) }
      : {};
    global.parties.p2 = {
      id: "p2", config: {}, meta, invites: [],
      members: [{ account_id: "host", role: "CAPTAIN" }, { account_id: "guest", role: "MEMBER" }],
    };
    global.Clients = [];
    const received = listen("guest");
    assert.equal((await call("DELETE", `${PARTY}/parties/p2/members/host`, "host")).status, 204);
    const update = received.find((message) => message.type.endsWith("PARTY_UPDATED"));
    assert.equal(update?.captain_id, "guest");
    assert.deepEqual(
      update.party_state_updated,
      assignments ? { "Default:RawSquadAssignments_j": '{"RawSquadAssignments":[{"memberId":"guest"}]}' } : {}
    );
  });
}

test("player search reads the typed text literally", async () => {
  let query;
  const find = mock.method(User, "find", (filter) => { query = filter; return lean([]); });
  const response = await fetch(`${base}/api/v1/search/me?prefix=${encodeURIComponent("A.b(")}`);
  find.mock.restore();
  assert.equal(response.status, 200);
  assert.ok(query.username_lower.test("a.b(c"));
  assert.ok(!query.username_lower.test("axb(c"));
});

test("daily quests stop when fewer than three are left", () => {
  const quests = ["Quest:A", "Quest:B", "Quest:C", "Quest:D"].map((templateId) => ({ templateId }));
  const owned = { 1: { templateId: "quest:a" }, 2: { templateId: "Quest:B" }, 3: { templateId: "Quest:C" } };
  assert.deepEqual(pickDailyQuests(quests, owned), [{ templateId: "Quest:D" }]);
  assert.equal(new Set(pickDailyQuests(quests, {})).size, 3);
  assert.equal(quests.length, 4);
});

test("claiming a quest saves and returns the V-Bucks and bumps each profile once", async () => {
  const [name] = loadChallengeData(2).questMap.keys();
  const profile = (items, attributes) => ({ rvn: 10, commandRevision: 10, items, stats: { attributes } });
  const doc = {
    accountId: "host",
    profiles: {
      athena: profile(
        { q: { templateId: `Quest:${name}`, attributes: { quest_state: "Completed" } } },
        { season_num: 2, tilted_active_season: 2, level: 1, book_purchased: true, book_level: 30 }
      ),
      common_core: profile({}, {}),
    },
  };
  let saved;
  const mocks = [
    mock.method(Profile.collection, "findOne", async () => structuredClone(doc)),
    mock.method(Profile.collection, "updateOne", async (filter, update) => { saved = update.$set; return { matchedCount: 1 }; }),
  ];
  const url = "/fortnite/api/game/v2/profile/host/client/ClaimQuestReward?profileId=athena";
  const body = await (await call("POST", url, "host", { questId: "q" })).json();
  mocks.forEach((m) => m.mock.restore());

  const core = body.multiUpdate[0];
  assert.equal(core.profileId, "common_core");
  assert.equal(core.profileChangesBaseRevision, 10);
  assert.deepEqual([body.profileRevision, core.profileRevision], [11, 11]);
  const vbucks = (items) => Object.values(items).filter((i) => /^Currency:/i.test(i.templateId)).reduce((sum, i) => sum + i.quantity, 0);
  assert.ok(vbucks(core.profileChanges[0].profile.items) > 0);
  assert.equal(vbucks(saved["profiles.common_core"].items), vbucks(core.profileChanges[0].profile.items));
});

for (const [name, command, banned] of [["ban", ban, false], ["unban", unban, true]]) {
  test(`/${name} only reports success when the account changed`, async () => {
    for (const modifiedCount of [0, 1]) {
      let reply;
      const target = { username: "guest", accountId: "guest", banned, updateOne: async () => ({ modifiedCount }) };
      const find = mock.method(User, "findOne", async () => target);
      await command({
        deferReply: async () => {},
        editReply: async (message) => { reply = message; },
        user: { username: "admin" },
        options: { getString: () => "reason", getUser: () => ({ id: "1", username: "guest" }) },
      });
      find.mock.restore();
      assert.equal(Boolean(reply.embeds), modifiedCount === 1);
      if (!modifiedCount) assert.match(reply.content, /Nothing was changed/);
    }
  });
}
