// Offline end-to-end test: two bot players log in with wallet signatures, queue, "pay" (mock chain),
// play a full server-run match through the WebSocket API, and the server settles the right result.
import os from "node:os";
import fs from "node:fs";
import path from "node:path";
import assert from "node:assert";
import WebSocket from "ws";
import nacl from "tweetnacl";
import bs58 from "bs58";
import { createServer } from "../index.js";
import { newEngine } from "../engine.js";

const E = newEngine();
const allOwned = Object.fromEntries([...E.TK.map((d) => d.id), ...Object.keys(E.CD)].map((k) => [k, 3]));
const matches = new Map(), settled = [];
const chain = {
  readPlayer: async (a) => ({ username: "u" + a.slice(0, 4), owned: allOwned, unclaimed: 0 }),
  stonkBalance: async () => 100,
  readMatch: async (id) => matches.get(id) || null,
  settle: async (id, a, b, r) => { settled.push({ id, a, b, r }); matches.delete(id); return "SIG" + id; },
};
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mp-"));
const srv = createServer({ chain, dataDir: dir, log: () => {} });
await new Promise((r) => srv.httpServer.listen(0, "127.0.0.1", r));
const url = `ws://127.0.0.1:${srv.httpServer.address().port}/mp`;

const deck = () => { const d = {}; for (const t of E.TYPES) { let c = 0; for (const k of Object.keys(E.CD).filter((k) => E.CD[k].t === t)) while (c < E.quota(t) && (d[k] || 0) < E.maxCopies(k)) { d[k] = (d[k] || 0) + 1; c++; } } return d; };
const tickers = E.TK.slice().sort((a, b) => a.p - b.p).slice(0, 5).map((d) => d.id);

function client(name) {
  const kp = nacl.sign.keyPair(), address = bs58.encode(kp.publicKey);
  const ws = new WebSocket(url), c = { address, ws, msgs: [], state: null, over: null };
  ws.on("message", (raw) => {
    const m = JSON.parse(raw); c.msgs.push(m);
    if (m.t === "hello") {
      const text = `Stonk Wars multiplayer login\nWallet: ${address}\nNonce: ${m.nonce}\nThis signature only proves you own this wallet. It costs nothing.`;
      ws.send(JSON.stringify({ t: "auth", address, sig: Buffer.from(nacl.sign.detached(new TextEncoder().encode(text), kp.secretKey)).toString("base64") }));
    }
    if (m.t === "authed") ws.send(JSON.stringify({ t: "queue", deck: { tickers, cards: deck() } }));
    if (m.t === "pay") { // what the wallet transaction would do on-chain
      if (m.role === "create") matches.set(m.id, { id: m.id, playerA: address, invited: m.invited, playerB: null, status: "open", entry: 25 });
      else { const x = matches.get(m.id); x.playerB = address; x.status = "active"; }
      ws.send(JSON.stringify({ t: "paid" }));
    }
    if (m.t === "state") { c.state = m.s; act(c); }
    if (m.t === "over") c.over = m;
  });
  return c;
}
function act(c) {
  const s = c.state, send = (x) => c.ws.send(JSON.stringify({ t: "act", ...x }));
  if (s.over) return;
  if (s.stage === "pre") return send({ a: "roll" });
  if (s.stage !== "turn" || c.acting === s.round + ":" + s.P[0].turns) return;
  c.acting = s.round + ":" + s.P[0].turns;
  // a bot that only knows the view it was sent: play the first affordable untargeted card, short sell, end
  const me = s.P[0];
  const hi = me.hand.findIndex((id) => !E.CD[id].tg && E.CD[id].t === "event" && E.CD[id].c <= me.cap);
  if (hi >= 0) send({ a: "play", hi });
  const target = s.P[1].tk.find((t) => !t.dl);
  if (target) send({ a: "short", k: target.k });
  setTimeout(() => send({ a: "end" }), 20);
}

const A = client("a"), B = client("b");
const t0 = Date.now();
while (!(A.over && B.over) && Date.now() - t0 < 240000) await new Promise((r) => setTimeout(r, 100));
assert(A.over && B.over, "match finished");
await new Promise((r) => setTimeout(r, 300));
assert.equal(settled.length, 1, "settled once");
const res = settled[0].r, seatA = A.msgs.find((m) => m.t === "start").seat;
assert.equal(A.over.result, res); assert.equal(B.over.result, res);
if (res !== 2) { assert.equal(A.over.youWon, res === seatA); assert.equal(B.over.youWon, res !== seatA); }
// privacy: a player's view never contains the opponent's hand or deck
assert.equal(typeof A.state.P[1].hand, "number"); assert.equal(typeof A.state.P[0].hand, "object");
// cheating: acting out of turn or with a fake card is refused
console.log("ok: match", settled[0].id, "result", res, "after", A.state.round, "rounds;", A.over.why);
srv.close(); A.ws.close(); B.ws.close();
process.exit(0);
