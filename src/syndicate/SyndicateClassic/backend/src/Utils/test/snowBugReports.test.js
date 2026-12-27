import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { applyProgression, grantMissingPassCosmetics } from '../syndicateProgressionCore.js';
import { ensureSeason5Bundles, progressSeason5Bundles } from '../syndicateSeason5Bundles.js';
import { progressSeasonChallenges } from '../syndicateSeasonChallenges.js';

function player(season, tier = 1) {
  return {
    items: {},
    stats: {
      attributes: {
        season_num: season,
        tilted_active_season: season,
        level: 1,
        book_purchased: true,
        book_level: tier,
      },
    },
  };
}
const find = (p, id) =>
  Object.values(p.items).find(i => i.templateId.toLowerCase() === id.toLowerCase());
const parts = p =>
  find(p, 'AthenaCharacter:cid_403_athena_commando_m_rooster').attributes.variants.find(
    v => v.channel === 'Parts'
  );
test('Sentinel unlocks on tier 99 and stays unequipped', () => {
  const p = player(9, 99);
  applyProgression({ athena: p, common_core: { items: {}, stats: { attributes: {} } } });
  assert.deepEqual(parts(p).owned, ['Stage1', 'Stage2']);
  assert.equal(parts(p).active, 'Stage1');
  const low = player(9, 98);
  grantMissingPassCosmetics(low);
  assert.deepEqual(parts(low).owned, ['Stage1']);
});
test('existing lockers repair once, preserve selections and respect paid track', () => {
  const p = player(9, 99);
  grantMissingPassCosmetics(p);
  parts(p).owned = ['Stage1'];
  assert.equal(grantMissingPassCosmetics(p), 1);
  parts(p).active = 'Stage2';
  assert.equal(grantMissingPassCosmetics(p), 0);
  assert.equal(parts(p).active, 'Stage2');
  const other = player(9, 99);
  other.stats.attributes.book_purchased = false;
  grantMissingPassCosmetics(other);
  assert.ok(!find(other, 'AthenaCharacter:cid_403_athena_commando_m_rooster'));
});
const chest = 'Quest_BR_Interact_Chests_Location_LootLake';
const objective = 'battlepass_interact_athena_treasurechest_lootlake';
test('S5 Loot Lake incremental and absolute counters never regress or exceed 7', () => {
  const p = player(5, 100);
  ensureSeason5Bundles(p);
  const send = (kind, count) =>
    progressSeason5Bundles(p, { kind, count, quest: 'Quest:' + chest, objective });
  const q = find(p, 'Quest:' + chest).attributes;
  send('quest_delta', 1);
  send('quest', 4);
  send('quest', 2);
  send('quest_delta', -1);
  assert.equal(q['completion_' + objective], 4);
  send('quest_delta', 4);
  assert.equal(q['completion_' + objective], 7);
  assert.equal(q.quest_state, 'Completed');
});
test('S5 floating collectibles advance separately', () => {
  const p = player(5, 100);
  ensureSeason5Bundles(p);
  const quest = 'Quest_BR_Interact_Floating_Object';
  for (const n of [1, 1, 2])
    progressSeason5Bundles(p, {
      quest,
      kind: 'quest_delta',
      count: 1,
      objective: 'battlepass_athena_generic_collect_a_0' + n,
    });
  const q = find(p, 'Quest:' + quest).attributes;
  assert.equal(q.completion_battlepass_athena_generic_collect_a_01, 1);
  assert.equal(q.completion_battlepass_athena_generic_collect_a_02, 1);
  assert.equal(q.completion_battlepass_athena_generic_collect_a_03, 0);
  for (let n = 3; n <= 7; n++) {
    assert.equal(q.quest_state, 'Active');
    progressSeason5Bundles(p, {
      quest,
      kind: 'quest_delta',
      count: 1,
      objective: 'battlepass_athena_generic_collect_a_0' + n,
    });
  }
  assert.equal(q.quest_state, 'Completed');
});
// Supply synthetic server exports in memory. Never replace a live game's files.
function mockExport(t, season, quests, extra = {}) {
  const matches = file => String(file).endsWith('season-' + season + '.json');
  const { readFileSync, statSync } = fs;
  t.mock.method(fs, 'statSync', (file, ...args) =>
    matches(file) ? { mtimeMs: -season - Object.keys(quests).length } : statSync(file, ...args)
  );
  t.mock.method(fs, 'readFileSync', (file, ...args) =>
    matches(file) ? JSON.stringify({ season, quests, ...extra }) : readFileSync(file, ...args)
  );
}
test('S5 native weekly stat requires the correct location and grants stars once', t => {
  mockExport(t, 5, {
    [chest]: {
      objectives: [{ name: objective, count: 7, stats: [{ type: 12, target: ['poi.lootlake'] }] }],
      rewards: [{ type: 'Token', name: 'BattleStar', qty: 5 }],
    },
  });
  const p = player(5, 100);
  ensureSeason5Bundles(p);
  const stat = tt =>
    progressSeasonChallenges(p, { kind: 'stats', stats: [{ t: 12, n: 7, tt }] }, 5, true).stars;
  assert.equal(stat(['poi.other']), 0);
  assert.equal(stat(['poi.lootlake']), 5);
  assert.equal(stat(['poi.lootlake']), 0);
});
test('S9 exact quest events complete only the matching objective', t => {
  mockExport(t, 9, { weekly: { objectives: [{ name: 'chests', count: 2 }] } });
  const p = player(9);
  p.items.q = { templateId: 'Quest:weekly', attributes: { quest_state: 'Active' } };
  for (const objective of ['other', 'chests', 'chests'])
    progressSeasonChallenges(p, { kind: 'quest_delta', quest: 'weekly', objective, count: 1 }, 9);
  assert.equal(p.items.q.attributes.quest_state, 'Completed');
  assert.equal(p.items.q.attributes.completion_chests, 2);
});

import { ensureSeasonChallenges } from '../syndicateSeasonChallenges.js';
test('Hot Wings requires ten distinct completed Fortbytes and repairs once', t => {
  const ids = Array.from({ length: 10 }, (_, i) => 'Fortbyte_' + (i + 1));
  mockExport(
    t,
    9,
    Object.fromEntries(ids.map(id => [id, { objectives: [{ name: 'find', count: 1 }] }])),
    {
      schedules: [{ id: 'Season9_Fortbyte_Schedule', entries: [{ bundle: 'bytes' }] }],
      bundles: [{ id: 'bytes', quests: ids }],
    }
  );
  const p = player(9);
  ensureSeasonChallenges(p, 9);
  for (const id of ids.slice(0, 9)) find(p, 'Quest:' + id).attributes.quest_state = 'Claimed';
  p.items.duplicate = structuredClone(find(p, 'Quest:' + ids[0]));
  ensureSeasonChallenges(p, 9);
  const wings = 'AthenaBackpack:bid_261_rooster';
  assert.ok(!find(p, wings));
  find(p, 'Quest:' + ids[9]).attributes.quest_state = 'Completed';
  p.stats.attributes.tilted_unlock_all = true;
  ensureSeasonChallenges(p, 9);
  assert.ok(!find(p, wings));
  p.stats.attributes.tilted_unlock_all = false;
  ensureSeasonChallenges(p, 9);
  ensureSeasonChallenges(p, 9);
  assert.equal(find(p, wings).quantity, 1);
});
