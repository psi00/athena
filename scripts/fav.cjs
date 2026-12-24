const { MongoClient } = require('C:/Users/James/Apps/SnowLauncherB6/Runtime/node_modules/mongodb');
(async () => {
  const client = new MongoClient('mongodb://127.0.0.1:27028');
  await client.connect();
  const db = client.db('project_tilted');
  const u = await db.collection('users').findOne({ username: 'ginger' });
  const doc = await db.collection('profiles').findOne({ accountId: u.accountId });
  const cur = doc.profiles.athena.stats.attributes.favorite_character;
  const next = process.argv[2];
  console.log('was:', cur);
  if (next) {
    await db.collection('profiles').updateOne({ accountId: u.accountId }, { $set: { 'profiles.athena.stats.attributes.favorite_character': next } });
    console.log('now:', next);
  }
  await client.close();
})().catch(e => { console.error(e); process.exit(1); });
