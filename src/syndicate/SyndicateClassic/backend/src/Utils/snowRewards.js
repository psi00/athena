import { verify, createHash } from 'node:crypto';
import { ensureSharedWallet, walletId } from './syndicateShopWallet.js';

const BOOST_HOURS = 72;
const MAX_BUCKS = 1_000_000;

export const snowId = accountId =>
  'SNOW-' +
  createHash('sha256')
    .update('Snow:v1:' + accountId)
    .digest('hex')
    .slice(0, 24)
    .toUpperCase();

export function decode(text, key, now = Date.now()) {
  const { body, signature } = JSON.parse(text);
  const data = Buffer.from(body, 'base64');
  if (!verify('sha256', data, key, Buffer.from(signature, 'base64'))) throw Error('Invalid signature');
  const reward = JSON.parse(data);
  if (
    !/^[a-f0-9]{32}$/.test(reward.id) ||
    !/^(ALL|SNOW-[A-F0-9]{24})$/.test(reward.target) ||
    !['xp', 'bucks'].includes(reward.kind) ||
    !Number.isSafeInteger(reward.amount) ||
    reward.amount < 1 ||
    (reward.kind === 'xp' ? reward.amount !== BOOST_HOURS : reward.amount > MAX_BUCKS) ||
    !Number.isSafeInteger(reward.until) ||
    reward.until <= now
  )
    throw Error('Expired or invalid reward');
  return reward;
}

export function xpFactor(profile, now = Date.now()) {
  return profile.snowBoostUntil > now ? 2 : 1;
}

function applyBoost(profile, filter, changes, now) {
  filter.snowBoostUntil = profile.snowBoostUntil ?? null;
  if (profile.snowBoostUntil > now) throw Error('Double XP is active. This code remains unused.');
  changes.snowBoostUntil = now + BOOST_HOURS * 3_600_000;
}

function creditWallet(commonCore, amount, changes, now) {
  ensureSharedWallet(commonCore);
  commonCore.items[walletId].quantity += amount;
  const balance = commonCore.items[walletId].quantity;
  if (!Number.isSafeInteger(balance)) throw Error('Balance overflow');
  commonCore.rvn++;
  commonCore.commandRevision = (commonCore.commandRevision || 0) + 1;
  commonCore.updated = new Date(now).toISOString();
  changes['profiles.common_core'] = commonCore;
}

export async function grant(profiles, accountId, reward, now = Date.now()) {
  if (reward.until <= now || (reward.target !== 'ALL' && reward.target !== snowId(accountId)))
    throw Error('Wrong player or expired');
  const profile = await profiles.findOne({
    accountId,
  });
  if (!profile) throw Error('Profile missing');
  if (profile.snowClaims?.includes(reward.id)) return 'Already redeemed';
  const commonCore = profile.profiles.common_core;
  if (profile.profiles.athena.stats.attributes.tilted_unlock_all) throw Error('Select progression mode');
  // Commit the grant and its receipt together, only if both profile revisions still match.
  const filter = {
    accountId,
    snowClaims: {
      $ne: reward.id,
    },
    'profiles.common_core.rvn': commonCore.rvn,
    'profiles.athena.rvn': profile.profiles.athena.rvn,
  };
  const changes = {};
  if (reward.kind === 'xp') {
    applyBoost(profile, filter, changes, now);
  } else {
    creditWallet(commonCore, reward.amount, changes, now);
  }
  const result = await profiles.updateOne(filter, {
    $set: changes,
    $addToSet: {
      snowClaims: reward.id,
    },
  });
  if (!result.modifiedCount) throw Error('Profile changed. Retry.');
  return reward.kind === 'xp'
    ? '2x XP until ' + new Date(changes.snowBoostUntil).toLocaleString()
    : reward.amount + ' Snow V-Bucks added';
}
