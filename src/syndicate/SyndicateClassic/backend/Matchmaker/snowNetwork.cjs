const fs = require('node:fs'),
  path = require('node:path'),
  net = require('node:net'),
  os = require('node:os');

function address(ip) {
  return typeof ip === 'string' && net.isIPv4(ip) && ip.startsWith('26.');
}

function settings() {
  const file = path.join(process.env.LOCALAPPDATA || '.', 'SnowConnect', 'network.json');
  if (!fs.existsSync(file)) return null;
  try {
    const config = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (config.mode === 'solo') return config;
    if (
      !address(config.local) ||
      !address(config.peer) ||
      config.peer === config.local ||
      !['host', 'join'].includes(config.mode)
    )
      return {
        mode: 'offline',
      };
    const peers = config.peers ?? [config.peer];
    if (
      !Array.isArray(peers) ||
      peers[0] !== config.peer ||
      peers.length > (config.mode === 'host' ? 3 : 1) ||
      peers.some(ip => !address(ip) || ip === config.local)
    )
      return {
        mode: 'offline',
      };
    config.peers = peers;
    const active = Object.entries(os.networkInterfaces()).some(
      ([name, addresses]) =>
        /radmin/i.test(name) && addresses.some(adapter => adapter.address === config.local)
    );
    return active
      ? config
      : {
          mode: 'offline',
        };
  } catch {
    return {
      mode: 'offline',
    };
  }
}
function effective(config) {
  return config && ['host', 'join'].includes(config.mode) ? config : { mode: 'solo' };
}

function host(runtime) {
  const config = settings();
  if (config) return config.mode === 'join' ? config.peer : '';
  try {
    return JSON.parse(fs.readFileSync(path.join(runtime, 'remote-host.json'), 'utf8')).host || '';
  } catch {
    return '';
  }
}

module.exports = {
  settings,
  effective,
  host,
  address,
};
