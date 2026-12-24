const { MongoClient } = require('C:/Users/James/Apps/SnowLauncherB6/Runtime/node_modules/mongodb');
(async () => {
  const client = new MongoClient('mongodb://127.0.0.1:27028');
  await client.connect();
  const db = client.db('project_tilted');
  const u = await db.collection('users').findOne({ username: process.argv[2] || 'ginger' });
  const doc = await db.collection('profiles').findOne({ accountId: u.accountId });
  for (const [name, p] of Object.entries(doc.profiles)) {
    const items = p?.items ? Object.keys(p.items).length : 0;
    const pref = p?.items ? Object.keys(p.items).filter(k => k.startsWith('tilted_unlockall')).length : 0;
    console.log(name, 'items', items, 'prefixed', pref);
    const attrs = p?.stats?.attributes || {};
    for (const k of Object.keys(attrs)) if (/fav|char|skin|slot|loadout/i.test(k)) console.log('   attr', k, JSON.stringify(attrs[k]).slice(0, 200));
  }
  const at = doc.profiles.athena;
  const keys = Object.keys(at.items || {});
  const byT = keys.filter(k => /AthenaCharacter/i.test(at.items[k]?.templateId || ''));
  console.log('athena character items:', byT.length, 'sample:', byT.slice(0,3).map(k => k + ' => ' + at.items[k].templateId));
  const prefKeys = keys.filter(k => k.startsWith('tilted_unlockall'));
  console.log('athena prefixed sample:', prefKeys.slice(0,3));
  const lk = at.stats?.attributes?.loadouts || [];
  console.log('loadouts count:', lk.length, 'first loadout:', JSON.stringify(lk[0]).slice(0, 700));
  console.log('athena favorite_character:', JSON.stringify(at.stats?.attributes?.favorite_character));
  console.log('athena stats attrs keys:', Object.keys(at.stats?.attributes || {}).filter(k => /fav|loadout|slot/i.test(k)));
  await client.close();
})().catch(e => { console.error(e); process.exit(1); });
