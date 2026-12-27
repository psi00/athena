import fs from 'node:fs/promises';
import path from 'node:path';
import { snowId, decode, grant } from './snowRewards.js';

const MAX_REQUEST_BYTES = 16_384;
const POLL_MS = 1_200;
const BATCH_SIZE = 5;

async function readReward(ticket) {
  const keys = await fs.readFile(new URL('./snow-public.pem', import.meta.url), 'utf8');
  let reward;
  for (const key of keys.match(/-----BEGIN PUBLIC KEY-----[\s\S]*?-----END PUBLIC KEY-----/g) || []) {
    try {
      reward = decode(ticket, key);
      break;
    } catch (e) {
      if (e.message !== 'Invalid signature') throw e;
    }
  }
  if (!reward) throw Error('Invalid signature');
  return reward;
}

export function startSnow(User, Profile, lock, isTravelling) {
  if (!process.env.LOCALAPPDATA) return;
  const inbox = path.join(process.env.LOCALAPPDATA, 'SnowConnect');
  let polling = false;

  async function handleRequest(file) {
    if ((await fs.stat(file)).size > MAX_REQUEST_BYTES) throw Error('File too large');
    const request = JSON.parse(await fs.readFile(file, 'utf8'));
    const users = await User.collection
      .find(
        {
          travelGuest: {
            $exists: false,
          },
          banned: {
            $ne: true,
          },
          username_lower: {
            $ne: 'syndicatehost',
          },
        },
        {
          projection: {
            accountId: 1,
            username: 1,
          },
        }
      )
      .toArray();
    if (request.list)
      return (
        users.map(profile => profile.username + '   ' + snowId(profile.accountId)).join('\n') ||
        'Create a Snow profile first'
      );
    const user = users.find(profile => snowId(profile.accountId) === request.player);
    if (!user || isTravelling(user.accountId)) throw Error('Select a local profile');
    const reward = await readReward(request.ticket);
    return lock(user.accountId, () => grant(Profile.collection, user.accountId, reward));
  }

  async function poll() {
    if (polling) return;
    polling = true;
    try {
      await fs.mkdir(inbox, {
        recursive: true,
      });
      const names = (await fs.readdir(inbox))
        .filter(n => /^[a-f0-9]{32}\.ask$/.test(n))
        .slice(0, BATCH_SIZE);
      for (const name of names) {
        const file = path.join(inbox, name);
        let message;
        try {
          message = await handleRequest(file);
        } catch (e) {
          message = 'Claim failed: ' + e.message;
        }
        await fs.writeFile(file + '.tmp', message);
        await fs.rename(file + '.tmp', file + '.reply');
        await fs.unlink(file);
      }
    } finally {
      polling = false;
    }
  }
  setInterval(() => poll().catch(e => console.error('Snow Connect', e.message)), POLL_MS).unref();
}
