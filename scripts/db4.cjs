const { MongoClient } = require('C:/Users/James/Apps/SnowLauncherB6/Runtime/node_modules/mongodb');
(async () => {
  const client = new MongoClient('mongodb://127.0.0.1:27028');
  await client.connect();
  const db = client.db('project_tilted');
  const u = await db.collection('users').findOne({ username: process.argv[2] || 'ginger' });
  const doc = await db.collection('profiles').findOne({ accountId: u.accountId });
  const at = doc.profiles.athena;
  const lo = at.items['sandbox_loadout'];
  console.log('sandbox_loadout:', JSON.stringify(lo).slice(0, 1500));
  console.log('slot items keys:', Object.keys(at.items).filter(k => /^tilted_unlockall_athenacharacter/.test(k)).map(k => k + ' -> ' + at.items[k].templateId).slice(0, 3));
  console.log('favorite_character:', at.stats.attributes.favorite_character);
  await client.close();
})().catch(e => { console.error(e); process.exit(1); });
