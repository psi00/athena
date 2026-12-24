const { MongoClient } = require('C:/Users/James/Apps/SnowLauncherB6/Runtime/node_modules/mongodb');

(async () => {
  const client = new MongoClient('mongodb://127.0.0.1:27028');
  await client.connect();
  const db = client.db('project_tilted');
  const cols = await db.listCollections().toArray();
  console.log('collections:', cols.map(c => c.name).join(', '));

  const arg = process.argv[2] || 'peek';
  if (arg === 'peek') {
    const users = await db.collection('users').find({}, { projection: { username: 1, email: 1, accountId: 1 } }).toArray().catch(e => [{ err: e.message }]);
    console.log('users:', JSON.stringify(users).slice(0, 600));
    const colls = cols.map(c => c.name);
    for (const name of colls) {
      const one = await db.collection(name).findOne({});
      if (!one) continue;
      console.log(name, 'keys:', Object.keys(one).join(','));
    }
  }
  await client.close();
})().catch(e => { console.error(e); process.exit(1); });
