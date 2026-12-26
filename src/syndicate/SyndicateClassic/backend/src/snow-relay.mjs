// Local stand-in for the Snow Tester relay (https://springs-relay.ewqxyyt.workers.dev).
// Runs on 127.0.0.1:8977 so the launcher's Discord Tester gate passes offline.
// The launcher exe is patched (see patch-exe.mjs) to point at this server.
import http from "node:http";

const PORT = Number(process.env.SNOW_RELAY_PORT || 8977);
const TOKEN = "snowlocal".padEnd(64, "0");
const NAME = process.env.SNOW_RELAY_NAME || "ginger";

const server = http.createServer((req, res) => {
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", () => {
    if (req.method === "GET") {
      res.writeHead(200, { "content-type": "text/html" });
      res.end("<html><body>Snow local tester relay</body></html>");
      return;
    }
    let body = {};
    try { body = JSON.parse(Buffer.concat(chunks).toString() || "{}"); } catch {}
    const reply = {
      ok: true,
      denied: false,
      name: NAME,
      status: "ok",
      token: body.token && String(body.token).length === 64 ? body.token : TOKEN,
      reason: null,
      latest: null,
    };
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(reply));
  });
});

server.on("error", (e) => {
  if (e && e.code === "EADDRINUSE") {
    console.log(`snow local relay: port ${PORT} already in use (another instance running)`);
    return;
  }
  throw e;
});

server.listen(PORT, "127.0.0.1", () => {
  console.log(`snow local relay listening on http://127.0.0.1:${PORT}`);
});
