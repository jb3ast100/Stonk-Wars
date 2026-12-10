// One server-run multiplayer match. Both players only send intents (play card hi on target k,
// short sell k, end turn, roll); the server checks them against the real rules and applies them.
// Each player gets their own view: their hand, but only the size of the opponent's hand and deck.
import { newEngine } from "./engine.js";

export const ROUNDS = 15;       // live matches last up to 15 rounds
export const TURN_SECS = 60;    // move timer per turn
export const PRE_SECS = 15;     // Flash window before each Market Roll
export const GRACE_SECS = 90;   // a disconnected player who isn't back by then forfeits

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export class GameMatch {
  /**
   * seats: [{ address, name, tickers: [tickerId x5], cards: {cardKey: n} }, ...] (seat 0 = on-chain player A)
   * send(seat, msg): deliver to that player if connected. onEnd(result): 0 = A won, 1 = B won, 2 = draw.
   */
  constructor(id, seats, send, onEnd) {
    this.id = id; this.seats = seats; this.send = send; this.onEnd = onEnd;
    this.E = newEngine();
    this.ready = [false, false];
    this.waiter = null;
    this.timer = null;
    this.deadline = 0; this.dlen = 0;
    this.fx = [];
    this.offline = [null, null]; // ms timestamp when the seat dropped
    this.finished = false;
    this.setup();
  }

  get g() { return this.E.g; }

  setup() {
    const E = this.E;
    E.S.rounds = ROUNDS; E.S.timer = TURN_SECS;
    const byId = Object.fromEntries(E.TK.map((d) => [d.id, d]));
    const cap = E.capOf();
    const mk = (i, seat) => ({
      i, name: i === 0 ? "You" : "Rival", ai: i === 1 ? 1 : 0, // ai flag only labels seat 1 in the rules' log lines
      tk: seat.tickers.map((id, j) => { const d = byId[id]; return { d, v: d.p, o: i, k: `t${i}${j}`, h: [d.p] }; }),
      hand: [], deck: E.shuffle(E.expand(seat.cards)), disc: [], wh: [], or: [], cap: 0, turns: 0, ss: 0,
    });
    const g = { maxR: ROUNDS, round: 0, ph: Math.floor(Math.random() * E.PH.length), frozen: 0, uid: 0, fx: [], log: [], first: Math.random() < 0.5 ? 0 : 1, stage: "pre", sel: null, face: null };
    E.g = g;
    g.P = [mk(0, this.seats[0]), mk(1, this.seats[1])];
    g.sc = [{ r: 0, a: E.value(g.P[0]), b: E.value(g.P[1]) }];
    g.P.forEach((p) => { const tot = p.tk.reduce((s, t) => s + t.d.p, 0), n = 5 + Math.max(0, Math.floor((cap - tot) / 10)) + (p.i !== g.first ? 1 : 0); for (let k = 0; k < n; k++) E.draw(p); });
    E.log(`The market opens in ${E.PH[g.ph].n}.`, "mkt");
    E.log(g.first === 0 ? "You won the coin flip and go first. Rival draws 1 extra card." : "Rival goes first. You draw 1 extra card.", "mkt");
  }

  // ---------- timing ----------
  arm(sec) { this.deadline = Date.now() + sec * 1000; this.dlen = sec; }
  /** Wait until resolve() is called or the deadline passes. */
  wait(sec) {
    this.arm(sec);
    return new Promise((res) => {
      const done = (why) => { clearTimeout(this.timer); this.waiter = null; this.deadline = 0; res(why); };
      this.waiter = done;
      this.timer = setTimeout(() => done("timeout"), sec * 1000);
    });
  }
  wake(why) { if (this.waiter) this.waiter(why); }

  // ---------- main loop ----------
  async run() {
    const E = this.E, g = this.g;
    this.broadcast();
    while (!g.over && g.round < g.maxR) {
      g.round++; g.face = null; g.stage = "pre"; this.ready = [false, false];
      E.log(`Round ${g.round} opens.`, "mkt");
      this.broadcast();
      if (!this.ready.every(Boolean)) await this.wait(PRE_SECS);
      if (g.over) break;
      g.stage = "roll"; this.broadcast(); await sleep(900);
      await this.roll();
      if (g.over) break;
      this.broadcast(); await sleep(1200);
      for (const i of [g.first, 1 - g.first]) {
        if (g.over) break;
        const p = g.P[i]; g.cur = i;
        E.beginTurn(p);
        if (g.over) break;
        g.stage = "turn";
        this.broadcast();
        await this.wait(this.offline[i] ? 5 : TURN_SECS); // a disconnected player's turns pass quickly
        if (g.over) break;
        E.endTurn(p);
        this.broadcast(); await sleep(250);
      }
      if (g.over) break;
      E.endRound();
      g.sc.push({ r: g.round, a: E.value(g.P[0]), b: E.value(g.P[1]) });
      this.broadcast();
    }
    if (!g.over) { const a = E.value(g.P[0]), b = E.value(g.P[1]); g.over = { w: a === b ? -1 : a > b ? 0 : 1, why: "Market Close", a, b }; E.log(`Market Close: you ${a}, Rival ${b}.`, "mkt"); }
    this.finish();
  }

  face() {
    const E = this.E, g = this.g, rnd = E.rnd, PH = E.PH;
    let f = rnd(PH[g.ph].d);
    if (f === "POP") { g.face = "POP"; E.log("POP! The Euphoria bubble bursts.", "mkt"); E.setPhase(3, "The pop"); f = rnd(PH[g.ph].d.filter((x) => x !== "POP")); }
    g.face = f;
    return f;
  }

  async roll() {
    const E = this.E, g = this.g, PH = E.PH;
    let f = this.face();
    // Quant Wizard: its owner may reject the roll once and reroll (the new roll stands)
    for (const i of [g.first, 1 - g.first]) {
      const p = g.P[i];
      if (g.over || !p.wh.some((w) => w.d.id === "quant")) continue;
      g.stage = "quant"; this.quantSeat = i; this.quantRe = false;
      g.qn = E.rollNet ? E.rollNet(p, f) : 0;
      this.broadcast();
      await this.wait(this.offline[i] ? 1 : 15);
      this.quantSeat = null; g.stage = "roll";
      if (this.quantRe) { E.log(`${p.name === "You" ? "Your" : "Rival's"} Quant Wizard rejects ${f > 0 ? "+" + f : f} and rerolls.`, i === 0 ? "you" : "bot"); this.broadcast(); await sleep(700); f = this.face(); }
    }
    g.face = f;
    E.log(`Market Roll: ${f > 0 ? "+" + f : f} in ${PH[g.ph].n}.`, "mkt");
    E.applyRoll(f);
  }

  finish() {
    if (this.finished) return;
    this.finished = true;
    clearTimeout(this.timer); clearInterval(this.graceIv);
    const g = this.g; g.stage = "over"; this.deadline = 0;
    const result = g.over.w === 0 ? 0 : g.over.w === 1 ? 1 : 2;
    this.result = result;
    this.broadcast();
    this.onEnd(result, g.over.why);
  }

  // ---------- player intents ----------
  act(seat, m) {
    const E = this.E, g = this.g;
    if (this.finished || g.over) return "The match is over.";
    const p = g.P[seat], myTurn = g.stage === "turn" && g.cur === seat, pre = g.stage === "pre";
    const find = (k) => [...g.P.flatMap((q) => [...q.tk, ...q.wh]), ...E.PH.map((_, ph) => ({ ph, k: "ph" + ph }))].find((x) => x.k === k);
    switch (m.a) {
      case "roll":
        if (!pre) return null;
        this.ready[seat] = true;
        if (this.ready.every(Boolean)) this.wake("ready"); else this.broadcast();
        return null;
      case "quant":
        if (g.stage !== "quant" || this.quantSeat !== seat) return null;
        this.quantRe = !!m.re; this.wake("quant");
        return null;
      case "end":
        if (!myTurn) return "It's not your turn.";
        this.wake("end");
        return null;
      case "forfeit":
        this.forfeit(seat, "Forfeit");
        return null;
      case "short": {
        if (!myTurn) return "It's not your turn.";
        if (p.ss) return "You already Short Sold this turn.";
        const t = find(m.k);
        if (!t || !E.targets(p, { short: 1 }).includes(t)) return "Not a valid target.";
        E.shortSell(p, t);
        break;
      }
      case "play": {
        const hi = m.hi | 0, id = p.hand[hi], c = id && E.CD[id];
        if (!c) return "That card isn't in your hand.";
        if (!(myTurn || (pre && c.flash))) return pre ? "Only Flash cards before the roll." : "Wait for your turn.";
        if (E.cost(p, id) > p.cap) return "Not enough Capital.";
        if (c.t === "whale" && p.wh.length >= 2) return "Max 2 Whales in play.";
        if (c.t === "order" && p.or.length >= 3) return "Max 3 Orders set.";
        if (id === "crackdown" && !g.P[1 - seat].wh.length) return "The Rival has no Whales to discard.";
        let t = null;
        if (c.tg) { t = find(m.k); if (!t || !E.targets(p, { hi }).includes(t)) return "Not a valid target."; }
        E.playCard(p, hi, t);
        break;
      }
      default:
        return "Unknown action.";
    }
    if (g.over) { this.wake("over"); return null; }
    this.broadcast();
    return null;
  }

  forfeit(seat, why) {
    const g = this.g;
    if (this.finished || g.over) return;
    g.over = { w: 1 - seat, why };
    this.E.log(seat === 0 ? `You forfeit (${why}).` : `Rival forfeits (${why}).`, "mkt");
    this.wake("over");
    if (!this.waiter) this.finish(); // finish() also runs when the loop wakes
  }

  setOnline(seat, on) {
    this.offline[seat] = on ? null : Date.now();
    if (on) { this.sendView(seat); this.broadcast(); return; }
    if (!this.graceIv) this.graceIv = setInterval(() => {
      for (const s of [0, 1]) if (this.offline[s] && Date.now() - this.offline[s] > GRACE_SECS * 1000) this.forfeit(s, "Disconnected");
      if (this.finished) clearInterval(this.graceIv);
    }, 1000);
    if (this.g.cur === seat && this.g.stage === "turn") this.wake("offline");
    if (this.g.stage === "pre") { this.ready[seat] = true; if (this.ready.every(Boolean)) this.wake("ready"); }
    this.broadcast();
  }

  // ---------- views ----------
  broadcast() {
    const fx = this.g.fx.splice(0);
    this.fx = fx;
    this.sendView(0); this.sendView(1);
  }
  sendView(seat) { this.send(seat, { t: "state", s: this.view(seat) }); }

  view(seat) {
    const g = this.g, E = this.E, sw = seat === 1, me = g.P[seat], op = g.P[1 - seat];
    const flip = (n) => (sw && (n === 0 || n === 1) ? 1 - n : n);
    const plain = (o) => { const r = {}; for (const [k, v] of Object.entries(o)) if (k !== "d" && typeof v !== "function") r[k] = v; return r; };
    const tk = (t) => ({ ...plain(t), id: t.d.id, o: flip(t.o) });
    const wh = (w) => ({ ...plain(w), id: w.d.id, o: flip(w.o) });
    const seeOrders = E.live(me).some((t) => t.d.id === "PLTR"); // Intel reveals enemy Orders
    const pl = (p, mine, i) => ({
      ...plain(p), i, name: mine ? "You" : "Rival", ai: mine ? 0 : 1,
      tk: p.tk.map(tk), wh: p.wh.map(wh),
      hand: mine ? p.hand.slice() : p.hand.length, deck: p.deck.length, disc: p.disc.length,
      or: mine || seeOrders ? p.or.slice() : p.or.length,
    });
    let stage = g.stage;
    if (stage === "turn") stage = g.cur === seat ? "turn" : "ai";
    else if (stage === "pre" && this.ready[seat]) stage = "roll";
    else if (stage === "quant" && this.quantSeat !== seat) stage = "roll";
    const over = g.over ? { ...g.over, w: flip(g.over.w), a: sw ? g.over.b : g.over.a, b: sw ? g.over.a : g.over.b } : null;
    return {
      id: String(this.id), qn: g.qn || 0, round: g.round, maxR: g.maxR, ph: g.ph, frozen: g.frozen, face: g.face, uid: g.uid,
      first: flip(g.first), cur: flip(g.cur), stage, over,
      sc: g.sc.map((x) => (sw ? { r: x.r, a: x.b, b: x.a } : x)),
      log: g.log.slice(0, 60).map((l) => logFor(l, seat)),
      fx: this.fx, deadlineIn: this.deadline ? Math.max(0, this.deadline - Date.now()) : 0, dlen: this.dlen,
      oppOffline: !!this.offline[1 - seat], oppName: this.seats[1 - seat].name, oppReady: this.ready[1 - seat],
      P: [pl(me, true, 0), pl(op, false, 1)],
    };
  }
}

// Log lines are written from seat 0's point of view ("You play…" / "Rival plays…", class you/bot).
// Seat 1 sees them flipped. Orders the other player sets stay hidden.
const VERBS = [["You Short Sell", "Rival Short Sells"], ["You play", "Rival plays"], ["You take", "Rival takes"], ["You are", "Rival is"], ["You forfeit", "Rival forfeits"], ["You won the coin flip and go first. Rival draws 1 extra card.", "Rival goes first. You draw 1 extra card."]];
function swapText(m) {
  const tok = [];
  let s = m;
  for (const [a, b] of VERBS) { s = s.split(a).join(`\u0000${tok.push(b) - 1}\u0000`).split(b).join(`\u0000${tok.push(a) - 1}\u0000`); }
  s = s.replace(/\bYour\b/g, "\u0001").replace(/\bRival's\b/g, "Your").replace(/\u0001/g, "Rival's");
  s = s.replace(/\bRival\b/g, "\u0002").replace(/\bYou\b/g, "Rival").replace(/\byou\b/g, "Rival").replace(/\u0002/g, "You");
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => tok[+i]);
}
export function logFor(l, seat) {
  const mine = seat === 0 ? l.c === "you" : l.c === "bot";
  if (!mine && /^You set .+\.$/.test(l.m) && l.c === "you") return { m: "Rival sets a face-down Order.", c: "bot" };
  if (seat === 0) return l;
  if (l.c === "bot" && l.m === "Rival sets a face-down Order.") return { m: "You set a face-down Order.", c: "you" };
  return { m: swapText(l.m), c: l.c === "you" ? "bot" : l.c === "bot" ? "you" : l.c };
}
