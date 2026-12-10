// Stonk Wars multiplayer server.
//
//   Players log in by signing a message with their wallet, send a deck built from cards they own,
//   and wait in a queue. Two queued players are paired; both pay the 25 STONK entry on-chain
//   (A creates an invite-only escrow, B joins it). The server checks the escrow on-chain, then runs
//   the whole match itself: players only send intents, the server applies the real rules. When the
//   match ends the server (the program's settle authority) reports the winner on-chain, which credits
//   45 STONK to the winner's account; the winner claims it from the game. The house keeps 5.
//
// Env: PORT (8787), HOST (127.0.0.1), RPC_URL, SERVER_KEYPAIR (settle authority JSON keypair),
//      MP_DATA (state folder, default ./data), GAME_FILE (default ../play/index.html).
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import { WebSocketServer } from "ws";
import nacl from "tweetnacl";
import bs58 from "bs58";
import * as defaultChain from "./chain.js";
import { GameMatch } from "./match.js";
import { newEngine } from "./engine.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const ENTRY = 25;
const PAY_SECS = 120; // each player gets this long to approve their entry payment
const loginText = (address, nonce) => `Stonk Wars multiplayer login\nWallet: ${address}\nNonce: ${nonce}\nThis signature only proves you own this wallet. It costs nothing.`;

export function createServer({ chain = defaultChain, dataDir = process.env.MP_DATA || path.join(here, "data"), log = console.log, fallback = null } = {}) {
  fs.mkdirSync(dataDir, { recursive: true });
  const ACTIVE = path.join(dataDir, "active.json"), HISTORY = path.join(dataDir, "matches.jsonl"), UNSETTLED = path.join(dataDir, "unsettled.json");
  const readJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, "utf8")); } catch { return d; } };
  const writeJson = (f, v) => { fs.writeFileSync(f + ".tmp", JSON.stringify(v, null, 1)); fs.renameSync(f + ".tmp", f); };
  const rules = newEngine();

  const sessions = new Map(); // address -> ws
  const queue = [];           // [{address, name, deck}]
  const pairs = new Map();    // matchId -> {id, seats, stage, timer}
  const games = new Map();    // matchId -> GameMatch
  const where = new Map();    // address -> matchId (pairing or playing)

  const send = (address, msg) => { const ws = sessions.get(address); if (ws && ws.readyState === 1) ws.send(JSON.stringify(msg)); };
  const persistActive = () => writeJson(ACTIVE, [...pairs.values()].filter((p) => p.stage === "playing").map((p) => ({ id: p.id, a: p.seats[0].address, b: p.seats[1].address, at: p.startedAt })));

  // ---------- settlement (retried until it lands; survives restarts) ----------
  let unsettled = readJson(UNSETTLED, []);
  async function settleLoop() {
    for (const u of [...unsettled]) {
      try {
        const m = await chain.readMatch(u.id);
        if (!m || m.status !== "active") { log("settle: match", u.id, "is no longer active, skipping"); }
        else { u.sig = await chain.settle(u.id, u.a, u.b, u.result); log("settled", u.id, "result", u.result, u.sig); }
        unsettled = unsettled.filter((x) => x !== u); writeJson(UNSETTLED, unsettled);
        fs.appendFileSync(HISTORY, JSON.stringify({ ...u, settledAt: new Date().toISOString() }) + "\n");
        for (const [s, addr] of [[0, u.a], [1, u.b]]) send(addr, { t: "settled", id: u.id, sig: u.sig || null, result: u.result, seat: s });
      } catch (e) { u.tries = (u.tries || 0) + 1; u.err = String(e.message || e); writeJson(UNSETTLED, unsettled); log("settle retry later", u.id, u.err); }
    }
  }
  const settleTimer = setInterval(() => { if (unsettled.length) settleLoop(); }, 15000);
  function queueSettle(id, a, b, result, why) { unsettled.push({ id, a, b, result, why, at: new Date().toISOString() }); writeJson(UNSETTLED, unsettled); settleLoop(); }

  // Matches that were running when the server stopped can't be finished fairly: refund both (settle as a draw).
  for (const m of readJson(ACTIVE, [])) if (!unsettled.some((u) => u.id === m.id)) queueSettle(m.id, m.a, m.b, 2, "server restarted mid-match: both refunded");
  writeJson(ACTIVE, []);

  // ---------- decks: only cards the wallet owns ----------
  function checkDeck(deck, owned) {
    const S = rules.S, CD = rules.CD, TKID = new Set(rules.TK.map((d) => d.id));
    if (!deck || !Array.isArray(deck.tickers) || typeof deck.cards !== "object") return "Send a deck.";
    const tks = deck.tickers;
    if (tks.length !== S.tk || new Set(tks).size !== tks.length || !tks.every((t) => TKID.has(t))) return `Pick ${S.tk} different Tickers.`;
    for (const t of tks) if (!owned[t]) return `You don't own the $${rules.TK.find((d) => d.id === t).s} Ticker.`;
    const tot = tks.reduce((s, t) => s + rules.TK.find((d) => d.id === t).p, 0);
    if (tot > rules.capOf()) return `Your Tickers total ${tot}, over the cap of ${rules.capOf()}.`;
    const cnt = { event: 0, whale: 0, order: 0 };
    for (const [k, n] of Object.entries(deck.cards)) {
      if (!CD[k] || !Number.isInteger(n) || n < 0) return "Unknown card in your deck.";
      if (!n) continue;
      if (n > rules.maxCopies(k)) return `Too many copies of ${CD[k].n}.`;
      if (n > (owned[k] || 0)) return `You own ${owned[k] || 0} of ${CD[k].n} but put ${n} in your deck.`;
      cnt[CD[k].t] += n;
    }
    for (const t of rules.TYPES) if (cnt[t] !== rules.quota(t)) return `Your deck needs exactly ${rules.quota("event")} Events, ${rules.quota("whale")} Whales and ${rules.quota("order")} Orders.`;
    return null;
  }

  function lobbyState(address) {
    const id = where.get(address), p = id && pairs.get(id);
    return { queued: queue.some((q) => q.address === address), queueSize: queue.length, inGames: games.size, match: p ? { id: p.id, stage: p.stage, seat: p.seats.findIndex((s) => s.address === address), opponent: p.seats.find((s) => s.address !== address).name } : null };
  }
  const pushLobby = () => { for (const a of sessions.keys()) if (!games.has(where.get(a))) send(a, { t: "lobby", ...lobbyState(a) }); };

  // ---------- pairing and entry payments ----------
  function tryPair() {
    while (queue.length >= 2) {
      const a = queue.shift(), bi = queue.findIndex((q) => q.address !== a.address);
      if (bi < 0) { queue.unshift(a); break; }
      const b = queue.splice(bi, 1)[0];
      const id = (BigInt(Date.now()) * 1000n + BigInt(crypto.randomInt(1000))).toString();
      const p = { id, seats: [a, b], stage: "payA" };
      pairs.set(id, p); where.set(a.address, id); where.set(b.address, id);
      log("paired", id, a.address, b.address);
      send(a.address, { t: "pay", id, role: "create", invited: b.address, opponent: b.name, secs: PAY_SECS });
      send(b.address, { t: "paired", id, opponent: a.name, waiting: "opponent" });
      p.timer = setTimeout(() => payTimeout(p), PAY_SECS * 1000);
      watchPayment(p);
    }
    pushLobby();
  }

  async function watchPayment(p) {
    // Trust the chain, not the client: poll the escrow until it shows the expected state.
    const t0 = Date.now();
    while (pairs.get(p.id) === p && (p.stage === "payA" || p.stage === "payB") && Date.now() - t0 < PAY_SECS * 2000) {
      await new Promise((r) => setTimeout(r, p.poke ? 300 : 2500)); p.poke = false;
      let m = null; try { m = await chain.readMatch(p.id); } catch (e) { continue; }
      if (p.stage === "payA" && m && m.status === "open" && m.playerA === p.seats[0].address && m.invited === p.seats[1].address && m.entry >= ENTRY) {
        p.stage = "payB"; clearTimeout(p.timer); p.timer = setTimeout(() => payTimeout(p), PAY_SECS * 1000);
        send(p.seats[0].address, { t: "paired", id: p.id, opponent: p.seats[1].name, waiting: "opponent" });
        send(p.seats[1].address, { t: "pay", id: p.id, role: "join", opponent: p.seats[0].name, secs: PAY_SECS });
      } else if (p.stage === "payB" && m && m.status === "active" && m.playerB === p.seats[1].address) {
        clearTimeout(p.timer); start(p); return;
      }
    }
  }

  function payTimeout(p) {
    if (pairs.get(p.id) !== p || p.stage === "playing") return;
    const [a, b] = p.seats;
    pairs.delete(p.id); where.delete(a.address); where.delete(b.address);
    if (p.stage === "payA") { // A never paid: nothing is locked. B goes back to the front of the queue.
      send(a.address, { t: "cancelled", id: p.id, why: "You didn't pay the entry in time." });
      send(b.address, { t: "cancelled", id: p.id, why: "Your opponent didn't pay. You're back in the queue.", requeued: true });
      queue.unshift(b);
    } else { // B never joined: A's entry sits in the escrow; A refunds it with cancel_match.
      send(a.address, { t: "refund", id: p.id, why: "Your opponent didn't pay. Get your 25 STONK back." });
      send(b.address, { t: "cancelled", id: p.id, why: "You didn't pay the entry in time." });
    }
    tryPair();
  }

  function start(p) {
    p.stage = "playing"; p.startedAt = new Date().toISOString();
    persistActive();
    const seats = p.seats;
    const g = new GameMatch(p.id, seats.map((s) => ({ address: s.address, name: s.name, tickers: s.deck.tickers, cards: s.deck.cards })),
      (seat, msg) => send(seats[seat].address, msg),
      (result, why) => {
        log("match over", p.id, "result", result, why);
        games.delete(p.id); pairs.delete(p.id); where.delete(seats[0].address); where.delete(seats[1].address);
        persistActive();
        for (const [i, s] of seats.entries()) send(s.address, { t: "over", id: p.id, result, why, youWon: result === i, draw: result === 2, payout: result === 2 ? ENTRY : result === i ? 45 : 0 });
        queueSettle(p.id, seats[0].address, seats[1].address, result, why);
        pushLobby();
      });
    games.set(p.id, g);
    for (const [i, s] of seats.entries()) { send(s.address, { t: "start", id: p.id, seat: i, opponent: seats[1 - i].name }); if (!sessions.has(s.address)) g.setOnline(i, false); }
    g.run().catch((e) => { log("match crashed", p.id, e); g.g.over = g.g.over || { w: -1, why: "Server error" }; g.finish(); });
  }

  // ---------- connections ----------
  const httpServer = http.createServer((req, res) => {
    if (req.url === "/mp/health") { res.writeHead(200, { "content-type": "application/json" }); return res.end(JSON.stringify({ ok: true, queue: queue.length, games: games.size, unsettled: unsettled.length })); }
    if (fallback) return fallback(req, res);
    res.writeHead(404); res.end();
  });
  const wss = new WebSocketServer({ server: httpServer, path: "/mp", maxPayload: 32 * 1024 });
  wss.on("connection", (ws) => {
    let me = null, nonce = crypto.randomBytes(16).toString("hex"), busy = false;
    const reply = (msg) => ws.readyState === 1 && ws.send(JSON.stringify(msg));
    reply({ t: "hello", nonce, entry: ENTRY, prize: 45 });
    let n = 0, win = Date.now();
    ws.on("message", async (raw) => {
      if (Date.now() - win > 1000) { win = Date.now(); n = 0; }
      if (++n > 30) return; // flood guard
      let m; try { m = JSON.parse(raw); } catch { return; }
      try {
        if (m.t === "auth") {
          const address = String(m.address || "");
          let ok = false;
          try { ok = nacl.sign.detached.verify(new TextEncoder().encode(loginText(address, nonce)), Buffer.from(String(m.sig), "base64"), bs58.decode(address)); } catch {}
          if (!ok) return reply({ t: "error", m: "Wallet signature didn't check out. Try connecting again." });
          nonce = crypto.randomBytes(16).toString("hex"); // one use
          const old = sessions.get(address); if (old && old !== ws) { try { old.send(JSON.stringify({ t: "error", m: "You opened Multiplayer in another tab.", fatal: true })); old.close(); } catch {} }
          sessions.set(address, ws); me = address;
          const pl = await chain.readPlayer(address).catch(() => null);
          reply({ t: "authed", address, username: pl && pl.username, ...lobbyState(address) });
          const id = where.get(address), g = id && games.get(id);
          if (g) { const seat = g.seats.findIndex((s) => s.address === address); reply({ t: "start", id, seat, opponent: g.seats[1 - seat].name, resumed: true }); g.setOnline(seat, true); }
          else if (id) { const p = pairs.get(id); if (p) reply(p.stage === "payA" && p.seats[0].address === address ? { t: "pay", id, role: "create", invited: p.seats[1].address, opponent: p.seats[1].name, secs: PAY_SECS } : p.stage === "payB" && p.seats[1].address === address ? { t: "pay", id, role: "join", opponent: p.seats[0].name, secs: PAY_SECS } : { t: "paired", id, opponent: p.seats.find((s) => s.address !== address).name, waiting: "opponent" }); }
          return;
        }
        if (!me) return reply({ t: "error", m: "Log in first." });
        if (m.t === "queue") {
          if (busy) return; busy = true;
          try {
            if (where.has(me)) return reply({ t: "error", m: "You're already in a match." });
            const pl = await chain.readPlayer(me);
            if (!pl) return reply({ t: "error", m: "This wallet has no Stonk Wars account yet. Mint a Starter Deck on the website first." });
            const bad = checkDeck(m.deck, pl.owned);
            if (bad) return reply({ t: "error", m: bad });
            const bal = await chain.stonkBalance(me);
            if (bal < ENTRY) return reply({ t: "error", m: `You need ${ENTRY} STONK for the entry fee. This wallet has ${bal}.` });
            const i = queue.findIndex((q) => q.address === me); if (i >= 0) queue.splice(i, 1);
            queue.push({ address: me, name: pl.username || me.slice(0, 6), deck: { tickers: m.deck.tickers, cards: m.deck.cards } });
            reply({ t: "queued", size: queue.length });
            tryPair();
          } finally { busy = false; }
          return;
        }
        if (m.t === "leave") { const i = queue.findIndex((q) => q.address === me); if (i >= 0) queue.splice(i, 1); reply({ t: "left" }); return pushLobby(); }
        if (m.t === "paid") { const p = pairs.get(where.get(me)); if (p) p.poke = true; return; }
        if (m.t === "declined") { const p = pairs.get(where.get(me)); if (p && p.stage !== "playing") { clearTimeout(p.timer); payTimeout(p); } return; }
        if (m.t === "act") {
          const g = games.get(where.get(me)); if (!g) return reply({ t: "error", m: "You're not in a match." });
          const seat = g.seats.findIndex((s) => s.address === me), err = g.act(seat, m);
          if (err) { reply({ t: "error", m: err }); g.sendView(seat); }
          return;
        }
        if (m.t === "lobby") return reply({ t: "lobby", ...lobbyState(me) });
      } catch (e) { log("error", e); reply({ t: "error", m: "Server error: " + (e.message || e) }); }
    });
    ws.on("close", () => {
      if (!me || sessions.get(me) !== ws) return;
      sessions.delete(me);
      const i = queue.findIndex((q) => q.address === me); if (i >= 0) queue.splice(i, 1);
      const g = games.get(where.get(me)); if (g) g.setOnline(g.seats.findIndex((s) => s.address === me), false);
      pushLobby();
    });
  });
  const ping = setInterval(() => wss.clients.forEach((c) => { try { c.ping(); } catch {} }), 25000);
  return { httpServer, wss, close() { clearInterval(settleTimer); clearInterval(ping); wss.close(); httpServer.close(); }, _state: { queue, pairs, games, get unsettled() { return unsettled; } } };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  const port = +(process.env.PORT || 8787), host = process.env.HOST || "127.0.0.1";
  const s = createServer();
  s.httpServer.listen(port, host, () => {
    let who = "(SERVER_KEYPAIR not set: results can't be settled)";
    try { who = defaultChain.serverKey().publicKey.toBase58(); } catch {}
    console.log(`stonk wars multiplayer server on ${host}:${port}/mp, settle key ${who}`);
  });
  // The site folder auto-pulls from GitHub. When the server's own code changes, exit while no match is
  // being paired or played, and systemd starts the new version. (The game rules file is re-read per match.)
  const files = ["index.js", "match.js", "engine.js", "chain.js", "package.json"].map((f) => path.join(here, f));
  const stamp = () => files.map((f) => { try { return fs.statSync(f).mtimeMs; } catch { return 0; } }).join();
  const boot = stamp();
  setInterval(() => {
    if (stamp() !== boot && s._state.games.size === 0 && s._state.pairs.size === 0) { console.log("code updated, restarting"); process.exit(0); }
  }, 30000);
}
