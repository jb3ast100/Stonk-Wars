// Stonk Wars on-chain client for the website (Solana Devnet).
// Cards live in an on-chain inventory (Player account), not NFTs. Builds the program's instructions by hand from the IDL,
// so the page only needs @solana/web3.js. Built to /chain.js with esbuild; see site/chain/README.md.
import { Keypair, PublicKey, Transaction, TransactionInstruction, SystemProgram, ComputeBudgetProgram } from "@solana/web3.js";
import { Buffer } from "buffer";

const D = {
  rpc: "https://api.devnet.solana.com",
  chain: "solana:devnet",
  program: "FZJuCBgfpbnaHJaCL1k6or5R236eWHppPs4vcv2DhRXg",
  mint: "6ANDaDLvSHzsjYgaVL3yjWqvFaSe54ivjnwDZEcVjdbq",
  decimals: 6,
  treasury: "5jTCiahMidLWMoLGU2DVYcTEa8S4K5gq5pAMArXGKdZ7", // default only; the live value is read from Config (byte 105)
  config: "HRCSWFXAZCABEa8sCC6DK3cKwTTMdjwDbtepkHTngMyz",
  catalog: "2mTb2L9TYTnxiJV7ZToSgepoqB7LbxeJg37HyjBYvLWu",
  slotHashes: "SysvarS1otHashes111111111111111111111111111",
  token: "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
  ata: "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL",
};
const K = {};
const pk = (s) => new PublicKey(s);
function keys() {
  if (K.program) return K;
  for (const k of ["program", "mint", "treasury", "config", "catalog", "slotHashes", "token", "ata"]) K[k] = pk(D[k]);
  K.system = SystemProgram.programId;
  return K;
}

// discriminators from the IDL (contracts-ci latest/stonk_wars.json, contracts commit 981ef50)
const IX = {
  create_player: [19, 178, 189, 216, 159, 134, 0, 192],
  buy_starter: [45, 151, 163, 65, 234, 65, 254, 26],
  buy_packs: [136, 30, 10, 209, 228, 139, 105, 138],
  reveal: [9, 35, 59, 190, 167, 249, 76, 115],
  close_pack: [228, 184, 178, 163, 87, 242, 15, 71],
  list_cards: [193, 232, 168, 187, 221, 52, 20, 216],
  cancel_listing: [41, 183, 50, 232, 230, 233, 157, 70],
  buy_listing: [115, 149, 42, 108, 44, 49, 140, 153],
  create_match: [107, 2, 184, 145, 70, 142, 17, 165],
  join_match: [244, 8, 47, 130, 192, 59, 179, 44],
  cancel_match: [142, 136, 247, 45, 92, 112, 180, 83],
  claim_timeout: [130, 234, 45, 53, 120, 90, 86, 178],
  claim_winnings: [161, 215, 24, 59, 14, 236, 242, 221],
};
const ACC = {
  Config: [155, 12, 170, 224, 30, 250, 204, 130],
  Listing: [218, 32, 50, 73, 43, 134, 26, 58],
  Pack: [244, 192, 97, 212, 134, 91, 198, 200],
  Match: [236, 63, 169, 38, 15, 56, 196, 162],
  Player: [205, 222, 112, 7, 165, 155, 206, 218],
};
const EV = { Revealed: [180, 7, 199, 88, 154, 19, 181, 154], RevealRetargeted: [54, 82, 74, 85, 8, 82, 45, 53] };
const ERRORS = {6000:"The dApp is paused",6001:"Math overflow",6008:"Unknown card id",6011:"The catalog has no card of a rarity a pack needs",6015:"This pack has already been revealed",6016:"This pack has not been revealed yet",6017:"The pack's block has not finished yet. Try again in a second",6018:"Wrong randomness account for this pack",6022:"Price must be above zero",6023:"The listing price changed",6025:"You do not own this card",6026:"Account mismatch",6027:"Match is not open",6028:"Match is not in progress",6029:"You cannot join your own match",6030:"This match is invite-only",6032:"The match has not timed out yet",6033:"Only a player in this match can do that",6035:"Usernames are 3 to 20 characters: letters, numbers and underscore",6036:"You don't have enough copies of that card",6037:"Quantity must be at least 1",6038:"Not enough cards left in this listing",6039:"This pack still has a reveal pending",6040:"Open your pending pack before buying another",6041:"No pack is waiting to be opened",6043:"You have no winnings to claim"};

const u64 = (n) => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(n)); return b; };
const u16 = (n) => { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; };
const str = (t) => { const b = Buffer.from(t, "utf8"), l = Buffer.alloc(4); l.writeUInt32LE(b.length); return Buffer.concat([l, b]); };
const data = (name, ...parts) => Buffer.concat([Buffer.from(IX[name]), ...parts]);
const m = (pubkey, w = false, s = false) => ({ pubkey, isWritable: w, isSigner: s });
const pda = (...seeds) => PublicKey.findProgramAddressSync(seeds, keys().program)[0];
const configPda = () => pda(Buffer.from("config"));
const playerPda = (owner) => pda(Buffer.from("player"), pk(owner).toBuffer());
const namePda = (username) => pda(Buffer.from("name"), Buffer.from(username.toLowerCase()));
const listingPda = (seller, nonce) => pda(Buffer.from("listing"), pk(seller).toBuffer(), u64(nonce));
const matchPda = (id) => pda(Buffer.from("match"), u64(id));
const vaultPda = (game) => pda(Buffer.from("vault"), game.toBuffer());
const prizesPda = () => pda(Buffer.from("prizes"));
const ataOf = (owner) => PublicKey.findProgramAddressSync([pk(owner).toBuffer(), keys().token.toBuffer(), keys().mint.toBuffer()], keys().ata)[0];
const cu = (units) => ComputeBudgetProgram.setComputeUnitLimit({ units });

// ---------- JSON-RPC ----------
// The endpoint can be swapped without rebuilding: window.STONK_RPC (set by the page) or localStorage "stonkwars.rpc".
const rpcUrl = () => { try { return (typeof window !== "undefined" && (window.STONK_RPC || localStorage.getItem("stonkwars.rpc"))) || D.rpc; } catch (e) { return D.rpc; } };
// Public devnet RPC rate-limits hard, so: at most 3 requests in flight, short cache for identical reads,
// and retry with exponential backoff on 429 / 5xx / network errors.
let rid = 0, inflight = 0;
const queue = [], cache = new Map();
const CACHEABLE = new Set(["getAccountInfo", "getMultipleAccounts", "getProgramAccounts", "getTokenAccountsByOwner", "getBalance"]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function slot() { if (inflight < 3) { inflight++; return; } await new Promise((r) => queue.push(r)); inflight++; }
function release() { inflight--; const n = queue.shift(); if (n) n(); }
async function rawRpc(method, params) {
  for (let attempt = 0; ; attempt++) {
    await slot();
    let r, j;
    try { r = await fetch(rpcUrl(), { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ jsonrpc: "2.0", id: ++rid, method, params }) }); j = r.status === 429 || r.status >= 500 ? null : await r.json(); }
    catch (e) { r = null; }
    finally { release(); }
    const limited = !r || r.status === 429 || r.status >= 500 || (j && j.error && (j.error.code === 429 || /rate|too many/i.test(j.error.message || "")));
    if (limited && attempt < 6) { const ra = r && +r.headers.get("retry-after"); await sleep(ra ? ra * 1000 : Math.min(8000, 400 * 2 ** attempt) + Math.random() * 300); continue; }
    if (!r) throw new Error("Can't reach Solana Devnet");
    if (!j) throw new Error("Solana Devnet is rate-limiting this site. Try again in a moment");
    if (j.error) { const e = new Error(j.error.message || "RPC error"); e.rpc = j.error; throw e; }
    return j.result;
  }
}
async function rpc(method, params, ttl = 4000) {
  if (!CACHEABLE.has(method)) return rawRpc(method, params);
  const k = method + JSON.stringify(params), hit = cache.get(k);
  if (hit && Date.now() - hit.t < ttl) return hit.p;
  const p = rawRpc(method, params); cache.set(k, { t: Date.now(), p });
  p.catch(() => cache.delete(k));
  if (cache.size > 300) cache.delete(cache.keys().next().value);
  return p;
}
const fresh = () => cache.clear(); // after a transaction lands
const b64 = (s) => Buffer.from(s, "base64");
async function account(addr) { const r = await rpc("getAccountInfo", [String(addr), { encoding: "base64", commitment: "confirmed" }]); return r.value ? { ...r.value, data: b64(r.value.data[0]) } : null; }
async function accounts(addrs) {
  const out = [];
  for (let i = 0; i < addrs.length; i += 100) {
    const r = await rpc("getMultipleAccounts", [addrs.slice(i, i + 100).map(String), { encoding: "base64", commitment: "confirmed" }]);
    out.push(...r.value.map((v) => (v ? { ...v, data: b64(v.data[0]) } : null)));
  }
  return out;
}
const enc58 = (buf) => { // base58 for memcmp of arbitrary bytes
  const A = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"; let n = BigInt("0x" + (Buffer.from(buf).toString("hex") || "0")), s = "";
  while (n > 0n) { s = A[Number(n % 58n)] + s; n /= 58n; } for (const b of buf) { if (b) break; s = "1" + s; } return s;
};

// ---------- decoders ----------
const eq = (a, b) => a.length >= b.length && b.every((x, i) => a[i] === x);
const key = (d, o) => new PublicKey(d.subarray(o, o + 32)).toBase58();
const u64r = (d, o) => d.readBigUInt64LE(o);
const toUi = (raw) => Number(raw) / 10 ** D.decimals;
function decodeConfig(d) {
  return {
    treasury: key(d, 105), starterPrice: toUi(u64r(d, 169)), boosterPrice: toUi(u64r(d, 177)), boxPrice: toUi(u64r(d, 185)), boxPacks: d[193],
    mintBurnBps: d.readUInt16LE(194), tradeFeeBps: d.readUInt16LE(196), tradeFeeBurnBps: d.readUInt16LE(198),
    matchEntry: toUi(u64r(d, 200)), paused: !!d[220],
    burned: { total: toUi(u64r(d, 221)), mint: toUi(u64r(d, 229)), fees: toUi(u64r(d, 237)), matches: toUi(u64r(d, 245)), treasury: toUi(u64r(d, 253)) },
    starters: Number(u64r(d, 261)), boosters: Number(u64r(d, 269)), boxes: Number(u64r(d, 277)), cardsMinted: Number(u64r(d, 285)), trades: Number(u64r(d, 293)), volume: toUi(u64r(d, 301)), matches: Number(u64r(d, 309)),
  };
}
function decodePlayer(d) {
  if (!d || !eq(d, ACC.Player)) return null;
  const cards = []; for (let i = 0; i < 200; i++) cards.push(d.readUInt16LE(88 + 2 * i));
  const ul = d.readUInt32LE(489);
  return { owner: key(d, 8), createdAt: Number(d.readBigInt64LE(40)), wins: d.readUInt32LE(48), losses: d.readUInt32LE(52), draws: d.readUInt32LE(56), noContests: d.readUInt32LE(60),
    staked: toUi(u64r(d, 64)), won: toUi(u64r(d, 72)), packsOpened: d.readUInt32LE(80), cardsOwned: d.readUInt32LE(84), cards, username: d.subarray(493, 493 + ul).toString("utf8"), pending: decodePending(d),
    unclaimed: d.length >= 537 ? toUi(u64r(d, 529)) : 0 }; // match winnings waiting in the prize pool (u64 at byte 529)
}
// The pack waiting to be opened (one per player): kind u8 (0 none, 1 booster, 2 box), count u8, target slot u64, at byte 513.
function decodePending(d) {
  if (d.length < 523 || !d[513]) return null;
  return { kind: d[513] === 2 ? "box" : "booster", count: d[514], targetSlot: Number(d.readBigUInt64LE(515)) };
}
function parseEvents(logs) {
  const out = [];
  for (const l of logs || []) {
    if (!l.startsWith("Program data: ")) continue;
    const d = b64(l.slice(14));
    if (eq(d, EV.Revealed) && d.length >= 76) { const n = d.readUInt32LE(72), cards = []; for (let i = 0; i < n && 76 + 2 * i + 2 <= d.length; i++) cards.push(d.readUInt16LE(76 + 2 * i)); out.push({ type: "revealed", owner: key(d, 40), cards }); }
    else if (eq(d, EV.RevealRetargeted) && d.length >= 48) out.push({ type: "retargeted", player: key(d, 8), targetSlot: Number(d.readBigUInt64LE(40)) });
  }
  return out;
}
function decodeListing(addr, d) {
  if (!d || !eq(d, ACC.Listing)) return null;
  return { listing: String(addr), seller: key(d, 8), card: d.readUInt16LE(40), quantity: d.readUInt16LE(42), price: toUi(u64r(d, 44)), priceRaw: u64r(d, 44).toString(), nonce: u64r(d, 52).toString(), createdAt: Number(d.readBigInt64LE(60)) };
}

// ---------- reads ----------
async function config() { const a = await account(D.config), c = decodeConfig(a.data); keys().treasury = pk(c.treasury); return c; }
const syncTreasury = () => config();
async function player(owner) { const a = await account(playerPda(owner)); return a ? decodePlayer(a.data) : null; }
async function nameTaken(username) { return !!(await account(namePda(username))); }
async function stonkBalance(owner) {
  const r = await rpc("getTokenAccountsByOwner", [owner, { mint: D.mint }, { encoding: "jsonParsed", commitment: "confirmed" }]);
  return r.value.reduce((s, x) => s + Number(x.account.data.parsed.info.tokenAmount.uiAmount || 0), 0);
}
async function solBalance(owner) { return (await rpc("getBalance", [owner, { commitment: "confirmed" }])).value / 1e9; }
async function programAccounts(filters) {
  const r = await rpc("getProgramAccounts", [D.program, { encoding: "base64", commitment: "confirmed", filters }]);
  return r.map((x) => ({ pubkey: x.pubkey, data: b64(x.account.data[0]) }));
}
async function listings() {
  return (await programAccounts([{ memcmp: { offset: 0, bytes: enc58(ACC.Listing) } }])).map((x) => decodeListing(x.pubkey, x.data)).filter((l) => l && l.quantity > 0);
}
// Ranked leaderboard: every Player account, W-L-D only (the inventory is sliced off to keep it small).
async function players() {
  const r = await rpc("getProgramAccounts", [D.program, { encoding: "base64", commitment: "confirmed", filters: [{ memcmp: { offset: 0, bytes: enc58(ACC.Player) } }] }]);
  return r.map((x) => decodePlayer(b64(x.account.data[0]))).filter(Boolean).map(({ cards, ...p }) => p);
}

// ---------- signing and sending ----------
// `wallet` is a Wallet Standard wallet (with `account`) or a legacy injected provider ({ legacy }).
async function signAll(wallet, txs) {
  if (wallet.legacy) {
    const p = wallet.legacy;
    if (txs.length > 1 && p.signAllTransactions) return (await p.signAllTransactions(txs)).map((t) => t.serialize());
    const out = []; for (const t of txs) out.push((await p.signTransaction(t)).serialize()); return out;
  }
  const f = wallet.wallet.features["solana:signTransaction"];
  if (!f) throw new Error(wallet.wallet.name + " can't sign transactions here");
  const inputs = txs.map((t) => ({ account: wallet.account, chain: D.chain, transaction: t.serialize({ requireAllSignatures: false, verifySignatures: false }) }));
  const res = await f.signTransaction(...inputs);
  return res.map((r) => r.signedTransaction);
}
const codeOf = (x) => { const j = JSON.stringify(x || ""), c = j.match(/"Custom":(\d+)/) || String(x && x.message || "").match(/0x([0-9a-f]+)/i); return c ? (c[0].startsWith("0x") ? parseInt(c[1], 16) : +c[1]) : null; };
function friendly(e) {
  const s = String((e && (e.message || e)) || "");
  const logs = (e && e.logs) || [];
  const mm = s.match(/custom program error: 0x([0-9a-f]+)/i) || logs.join("\n").match(/Error Number: (\d+)/);
  const free = e && e.preflight ? ". Nothing was charged" : "";
  if (mm) { const code = mm[0].startsWith("custom") ? parseInt(mm[1], 16) : +mm[1]; if (ERRORS[code]) return ERRORS[code] + free; if (code === 1) return "Not enough STONK or SOL for this" + free;
    return "The Stonk Wars program rejected this (error " + code + ")" + (free ? free + ". Reload the page in case the site was updated, then try again" : ""); }
  if (/insufficient (funds|lamports)/i.test(s + logs.join(" "))) return "Not enough devnet SOL to pay fees and rent";
  if (/Attempt to debit an account but found no record of a prior credit/i.test(s)) return "This wallet has no devnet SOL yet";
  if (/reject|denied|cancel|declined/i.test(s)) return "Cancelled in the wallet. Nothing was charged";
  if (/unexpected error|internal error|something went wrong/i.test(s)) return "Your wallet hit an error before it signed (\u201c" + s.slice(0, 60) + "\u201d). This usually means its own devnet connection was slow, for example when the network fee still shows \u201cLoading\u2026\u201d. Nothing was charged. Wait for the fee to load in the wallet, then try again";
  if (/approval took too long/i.test(s)) return "The wallet approval took too long and the transaction expired. Try again and approve within a minute";
  if (/expired|blockhash/i.test(s)) return "The network didn't confirm the transaction in time. Try again";
  return s.slice(0, 160) || "Transaction failed";
}
// Send with skipPreflight (a lagging RPC node can't reject a fresh blockhash), rebroadcast every 2s until the
// transaction confirms, fails, or its blockhash really expires (checked against lastValidBlockHeight).
async function land(raw, lastValid) {
  const b64tx = Buffer.from(raw).toString("base64"), opts = { encoding: "base64", skipPreflight: true, maxRetries: 0 };
  let sig;
  try { sig = await rawRpc("sendTransaction", [b64tx, opts]); }
  catch (e) { const err = new Error(e.message); err.logs = e.rpc && e.rpc.data && e.rpc.data.logs; throw err; }
  const t0 = Date.now(); let lastSend = t0, n = 0;
  while (Date.now() - t0 < 150000) {
    await sleep(n++ < 5 ? 800 : 1500);
    const s = (await rawRpc("getSignatureStatuses", [[sig]])).value[0];
    if (s && s.err) { const e = new Error("Transaction failed: " + JSON.stringify(s.err)); e.txErr = s.err; const c = s.err.InstructionError && s.err.InstructionError[1] && s.err.InstructionError[1].Custom; if (c != null) e.message = "custom program error: 0x" + c.toString(16); if (s.err.InstructionError && s.err.InstructionError[1] === "InsufficientFundsForRent" || JSON.stringify(s.err).includes("InsufficientFunds")) e.message = "insufficient funds"; throw e; }
    if (s && (s.confirmationStatus === "confirmed" || s.confirmationStatus === "finalized")) return sig;
    if (Date.now() - lastSend > 2000) { lastSend = Date.now(); rawRpc("sendTransaction", [b64tx, opts]).catch(() => {}); }
    if (lastValid && n % 3 === 0) { const h = await rawRpc("getBlockHeight", [{ commitment: "confirmed" }]).catch(() => 0); if (h > lastValid) { const s2 = (await rawRpc("getSignatureStatuses", [[sig], { searchTransactionHistory: true }])).value[0]; if (s2 && !s2.err) return sig; throw new Error("expired: block height exceeded"); } }
  }
  throw new Error("Timed out waiting for confirmation of " + sig);
}
async function latest() { return (await rawRpc("getLatestBlockhash", [{ commitment: "confirmed" }])).value; }
async function blockhash() { return (await latest()).blockhash; }
const PRIORITY = ComputeBudgetProgram.setComputeUnitPrice({ microLamports: 20000 }); // ~0.000004 SOL per 200k CU: helps devnet transactions land
function tx(payer, ixs, bh) { const t = new Transaction({ feePayer: payer, recentBlockhash: bh }); t.add(PRIORITY); ixs.forEach((i) => t.add(i)); return t; }
// Test-run a transaction before the wallet opens, so a program error shows on the site instead of as a wallet warning.
async function preflight(payer, ixs) {
  const r = await simulateOk(payer, ixs);
  if (r.ok) return;
  const c = codeOf(r.err), e = new Error(c != null ? "custom program error: 0x" + c.toString(16) : "The network rejected this transaction in a test run: " + JSON.stringify(r.err));
  e.logs = r.logs; e.preflight = true; throw e;
}
// Sign a batch with one wallet prompt (fresh blockhash fetched right before), then land them in order.
async function run(wallet, ixGroups, onSent) {
  const payer = pk(wallet.address), sigs = [];
  await preflight(payer, ixGroups[0]);
  for (let i = 0; i < ixGroups.length; i += 10) {
    const part = ixGroups.slice(i, i + 10), L = await latest();
    const signed = await signAll(wallet, part.map((g) => tx(payer, g, L.blockhash)));
    const h = await rawRpc("getBlockHeight", [{ commitment: "confirmed" }]).catch(() => 0);
    if (h && h > L.lastValidBlockHeight) throw new Error("expired while waiting for the wallet: the approval took too long");
    for (const raw of signed) { const sig = await land(raw, L.lastValidBlockHeight); fresh(); sigs.push(sig); onSent && onSent(sigs.length, ixGroups.length, sig); }
  }
  return sigs;
}
async function simulateOk(payer, ixs) {
  const bh = await blockhash(), t = tx(payer, ixs, bh);
  const raw = t.serialize({ requireAllSignatures: false, verifySignatures: false });
  const r = await rpc("simulateTransaction", [Buffer.from(raw).toString("base64"), { encoding: "base64", sigVerify: false, replaceRecentBlockhash: true, commitment: "confirmed" }]);
  return { ok: !r.value.err, logs: r.value.logs || [], err: r.value.err };
}

// ---------- instructions ----------
const ixCreatePlayer = (owner, username) => new TransactionInstruction({ programId: keys().program, data: data("create_player", str(username)), keys: [
  m(owner, true, true), m(playerPda(owner), true), m(namePda(username), true), m(keys().system)] });
const ixBuyStarter = (buyer) => { const k = keys(); return new TransactionInstruction({ programId: k.program, data: data("buy_starter"), keys: [
  m(buyer, true, true), m(configPda(), true), m(k.catalog), m(playerPda(buyer), true), m(k.mint, true), m(ataOf(buyer), true), m(k.treasury, true), m(k.token), m(k.system)] }); };
// Packs: buy_packs records a pending pack on the Player account (target = the purchase slot); reveal, sent in a later
// slot, draws the cards from that slot's hash in the SlotHashes sysvar. No signer needed beyond the fee payer.
const ixBuyPacks = (buyer, isBox) => { const k = keys(); return new TransactionInstruction({ programId: k.program, data: data("buy_packs", Buffer.from([isBox ? 1 : 0])), keys: [
  m(buyer, true, true), m(configPda(), true), m(playerPda(buyer), true), m(k.mint, true), m(ataOf(buyer), true), m(k.treasury, true), m(k.token), m(k.system)] }); };
const ixReveal = (owner) => { const k = keys(); return new TransactionInstruction({ programId: k.program, data: data("reveal"), keys: [m(playerPda(owner), true), m(configPda(), true), m(k.catalog), m(k.slotHashes)] }); };
const ixClosePack = (owner, pack) => new TransactionInstruction({ programId: keys().program, data: data("close_pack"), keys: [m(owner, true, true), m(pack, true)] });
const ixList = (seller, nonce, card, qty, priceRaw) => new TransactionInstruction({ programId: keys().program, data: data("list_cards", u64(nonce), u16(card), u16(qty), u64(priceRaw)), keys: [
  m(seller, true, true), m(configPda()), m(playerPda(seller), true), m(listingPda(seller, nonce), true), m(keys().system)] });
const ixCancel = (seller, listing) => new TransactionInstruction({ programId: keys().program, data: data("cancel_listing"), keys: [m(seller, true, true), m(playerPda(seller), true), m(pk(listing), true)] });
function ixBuyListing(buyer, l, qty) {
  const k = keys(), seller = pk(l.seller);
  return new TransactionInstruction({ programId: k.program, data: data("buy_listing", u16(qty), u64(BigInt(l.priceRaw))), keys: [
    m(buyer, true, true), m(configPda(), true), m(playerPda(buyer), true), m(pk(l.listing), true), m(seller, true), m(k.mint, true),
    m(ataOf(buyer), true), m(ataOf(seller), true), m(k.treasury, true), m(k.token), m(k.ata), m(k.system)] });
}

// ---------- flows ----------
const newNonce = () => Date.now() * 1000 + Math.floor(Math.random() * 1000);
const USERNAME = /^[A-Za-z0-9_]{3,20}$/;

// One-time account (Player PDA + username reservation). Needed before buying, trading or ranked play.
async function createPlayer(wallet, username) {
  if (!USERNAME.test(username)) throw new Error(ERRORS[6035]);
  if (await nameTaken(username)) throw new Error("That username is taken");
  return run(wallet, [[ixCreatePlayer(pk(wallet.address), username)]]);
}
// The wallet is the account: the program still keeps a per-wallet Player record (inventory + W-L-D), so the first
// mint or purchase creates it in the same transaction. Its username is just the start of the wallet address.
async function accountIxs(owner) {
  fresh();
  if (await player(owner.toBase58())) return [];
  const a = owner.toBase58();
  for (const n of [12, 16, 20]) { const name = a.slice(0, n); if (!(await nameTaken(name))) return [ixCreatePlayer(owner, name)]; }
  throw new Error("Could not set up your account. Try again");
}
// Starter deck: one transaction, the 35 cards land straight in the inventory. Returns the card ids.
async function buyStarter(wallet) {
  await syncTreasury();
  const me = pk(wallet.address), pre = await accountIxs(me), before = pre.length ? { cards: Array(200).fill(0) } : await player(wallet.address);
  await run(wallet, [[...pre, ixBuyStarter(me)]]);
  fresh(); const after = await player(wallet.address), ids = [];
  after.cards.forEach((n, id) => { for (let i = 0; i < n - before.cards[id]; i++) ids.push(id); });
  return ids;
}
// ---------- packs ----------
// Each wallet request holds only transactions that pass the wallet's own test run on their own (Phantom flags the
// whole request as unsafe otherwise): the payment is one approval, and once it has landed and its block has finished,
// the opening is a second. The reveal goes out right away: the program only opens a pack from its purchase slot's
// hash, and a reveal more than ~3 minutes late re-targets instead of opening.
async function txLogs(sig) {
  for (let i = 0; i < 8; i++) {
    const t = await rawRpc("getTransaction", [sig, { commitment: "confirmed", encoding: "json", maxSupportedTransactionVersion: 0 }]).catch(() => null);
    if (t && t.meta) return t.meta.logMessages || [];
    await sleep(700);
  }
  return null;
}
const diff = (before, after) => { const ids = []; after.cards.forEach((n, id) => { for (let i = 0; i < n - before.cards[id]; i++) ids.push(id); }); return ids; };
// Wait until the pending pack's block has finished, so the reveal passes a test run (ours and the wallet's).
async function waitRevealable(owner) {
  const t0 = Date.now();
  for (;;) {
    const r = await simulateOk(owner, [cu(1400000), ixReveal(owner)]), c = codeOf(r.err) || ((r.logs.join("\n").match(/Error Number: (\d+)/) || [])[1] | 0) || null;
    if (r.ok) return true;
    if (c === 6041) return false; // nothing pending (already opened)
    if (c !== 6017) { const e = new Error(c ? "custom program error: 0x" + c.toString(16) : "Opening the pack failed: " + JSON.stringify(r.err)); e.logs = r.logs; throw e; }
    if (Date.now() - t0 > 45000) throw new Error("The network is slow to finish your pack's block. Open it from the Mint page in a moment");
    await sleep(500);
  }
}
// Open the pending pack: one approval per attempt (a late reveal re-targets first, then the next attempt opens it).
async function revealPending(wallet, step) {
  const owner = pk(wallet.address);
  fresh(); const before = await player(owner.toBase58());
  if (!before || !before.pending) throw new Error(ERRORS[6041]);
  for (let attempt = 0; attempt < 3; attempt++) {
    if (!(await waitRevealable(owner))) { fresh(); return diff(before, await player(owner.toBase58())); }
    step("signopen");
    const L = await latest(), [raw] = await signAll(wallet, [tx(owner, [cu(1400000), ixReveal(owner)], L.blockhash)]);
    step("reveal");
    let sig;
    try { sig = await land(raw, L.lastValidBlockHeight); } catch (e) { if (codeOf(e) === 6017) continue; if (codeOf(e) === 6041) { fresh(); return diff(before, await player(owner.toBase58())); } e.pending = true; throw e; }
    fresh();
    const ev = parseEvents(await txLogs(sig)), rv = ev.find((x) => x.type === "revealed");
    if (rv) return rv.cards;
    if (ev.some((x) => x.type === "retargeted")) continue;
    const after = await player(owner.toBase58());
    if (after && !after.pending) return diff(before, after);
  }
  const e = new Error("Your pack is paid for but didn't open yet. Open it from the Mint page"); e.pending = true; throw e;
}
// steps: [{ buy: [ix...] | null }]. Returns [{ cards }] per pack opened.
async function runPacks(wallet, steps, onStep) {
  const owner = pk(wallet.address), out = [], total = steps.length;
  const step = (s) => onStep && onStep(s, out.length, total);
  try {
    for (const st of steps) {
      if (st.buy) {
        await preflight(owner, st.buy);
        step("sign");
        const L = await latest(), [raw] = await signAll(wallet, [tx(owner, st.buy, L.blockhash)]);
        const h = await rawRpc("getBlockHeight", [{ commitment: "confirmed" }]).catch(() => 0);
        if (h && h > L.lastValidBlockHeight) throw new Error("expired while waiting for the wallet: the approval took too long");
        step("buy"); await land(raw, L.lastValidBlockHeight); fresh();
      }
      const cards = await revealPending(wallet, step);
      out.push({ cards });
      step("opened");
    }
  } catch (e) { e.opened = out; throw e; }
  return out;
}
// Boosters / box: approve the payment, then the opening a second later. A pack left pending by an earlier visit is
// opened first (the program allows one pending pack per player).
async function buyPacks(wallet, kind, qty = 1, onStep) {
  await syncTreasury(); fresh();
  const me = pk(wallet.address), p0 = await player(wallet.address), pre = p0 ? [] : await accountIxs(me), steps = [];
  if (p0 && p0.pending) steps.push({ buy: null });
  const n = kind === "box" ? 1 : qty;
  for (let i = 0; i < n; i++) steps.push({ buy: [cu(300000), ...(i ? [] : pre), ixBuyPacks(me, kind === "box")] });
  return runPacks(wallet, steps, onStep);
}
// Open the pack left pending (closed tab, failed reveal): one approval.
async function open(wallet, onStep) { return runPacks(wallet, [{ buy: null }], onStep); }

// ---------- exchange ----------
async function list(wallet, card, qty, priceEach) {
  const raw = BigInt(Math.round(priceEach * 10 ** D.decimals));
  return run(wallet, [[ixList(pk(wallet.address), newNonce(), card, qty, raw)]]);
}
async function cancel(wallet, l) { return run(wallet, [[ixCancel(pk(wallet.address), l.listing)]]); }
async function buyListing(wallet, l, qty = 1) { await syncTreasury(); const me = pk(wallet.address); return run(wallet, [[cu(300000), ...(await accountIxs(me)), ixBuyListing(me, l, qty)]]); }

// ---------- live PvP escrow (25 STONK each; the game server settles and updates W-L-D) ----------
function decodeMatch(addr, d) {
  if (!d || !eq(d, ACC.Match)) return null;
  const dflt = "11111111111111111111111111111111", b = key(d, 48), inv = key(d, 80);
  return { match: String(addr), matchId: d.readBigUInt64LE(8).toString(), playerA: key(d, 16), playerB: b === dflt ? null : b, invited: inv === dflt ? null : inv,
    entry: toUi(u64r(d, 112)), status: d[120] === 0 ? "open" : "active", createdAt: Number(d.readBigInt64LE(121)), startedAt: Number(d.readBigInt64LE(129)) };
}
async function readMatch(matchId) { const g = matchPda(matchId), a = await account(g); return a ? decodeMatch(g, a.data) : null; }
async function openMatches() {
  const L = await programAccounts([{ memcmp: { offset: 0, bytes: enc58(ACC.Match) } }, { memcmp: { offset: 120, bytes: enc58([0]) } }]);
  return L.map((x) => decodeMatch(x.pubkey, x.data)).filter(Boolean);
}
async function createMatch(wallet, invited = null, matchId = newNonce()) {
  const k = keys(), a = pk(wallet.address), g = matchPda(matchId);
  await run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("create_match", u64(matchId), (invited ? pk(invited) : PublicKey.default).toBuffer()), keys: [
    m(a, true, true), m(configPda()), m(playerPda(a)), m(g, true), m(vaultPda(g), true), m(k.mint), m(ataOf(a), true), m(k.token), m(k.system)] })]]);
  return String(matchId);
}
async function joinMatch(wallet, matchId) {
  const k = keys(), b = pk(wallet.address), g = matchPda(matchId);
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("join_match"), keys: [
    m(b, false, true), m(playerPda(b)), m(configPda()), m(g, true), m(vaultPda(g), true), m(k.mint), m(ataOf(b), true), m(k.token)] })]]);
}
async function cancelMatch(wallet, matchId) {
  const k = keys(), a = pk(wallet.address), g = matchPda(matchId);
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("cancel_match"), keys: [
    m(a, true, true), m(configPda()), m(g, true), m(vaultPda(g), true), m(k.mint), m(ataOf(a), true), m(k.token)] })]]);
}
async function claimTimeout(wallet, matchId) {
  const k = keys(), me = pk(wallet.address), g = matchPda(matchId), mt = await readMatch(matchId);
  if (!mt || !mt.playerB) throw new Error("Match is not in progress");
  const A = pk(mt.playerA), B = pk(mt.playerB);
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("claim_timeout"), keys: [
    m(me, false, true), m(configPda()), m(g, true), m(A, true), m(playerPda(A), true), m(playerPda(B), true), m(vaultPda(g), true), m(k.mint), m(ataOf(A), true), m(ataOf(B), true), m(k.token)] })]]);
}

// ---------- multiplayer winnings: the game server credits the winner, the winner claims from the prize pool ----------
const ixAtaIdempotent = (payer, owner) => { const k = keys(); return new TransactionInstruction({ programId: k.ata, data: Buffer.from([1]), keys: [
  m(payer, true, true), m(ataOf(owner), true), m(owner), m(k.mint), m(k.system), m(k.token)] }); };
const ixClaimWinnings = (owner) => { const k = keys(); return new TransactionInstruction({ programId: k.program, data: data("claim_winnings"), keys: [
  m(owner, false, true), m(configPda()), m(playerPda(owner), true), m(prizesPda(), true), m(k.mint), m(ataOf(owner), true), m(k.token)] }); };
async function claimWinnings(wallet) { const me = pk(wallet.address); return run(wallet, [[ixAtaIdempotent(me, me), ixClaimWinnings(me)]]); }
// Sign a plain-text message (used to log in to the multiplayer server). Returns the 64-byte signature as base64.
async function signMessage(wallet, text) {
  const msg = new TextEncoder().encode(text);
  let sig;
  if (wallet.legacy) { if (!wallet.legacy.signMessage) throw new Error("This wallet can't sign messages"); const r = await wallet.legacy.signMessage(msg, "utf8"); sig = r.signature || r; }
  else { const f = wallet.wallet.features["solana:signMessage"]; if (!f) throw new Error(wallet.wallet.name + " can't sign messages"); const [r] = await f.signMessage({ account: wallet.account, message: msg }); sig = r.signature; }
  return Buffer.from(sig).toString("base64");
}

window.StonkChain = { D, fresh, rpcUrl, config, player, nameTaken, players, stonkBalance, solBalance, listings, createPlayer, buyStarter, buyPacks, open, list, cancel, buyListing,
  createMatch, joinMatch, cancelMatch, claimTimeout, readMatch, openMatches, claimWinnings, signMessage, accountIxs, friendly, USERNAME,
  _test: { ixCreatePlayer, ixBuyStarter, ixBuyPacks, ixReveal, ixClosePack, ixList, ixCancel, ixBuyListing, playerPda, namePda, listingPda, matchPda, vaultPda, ataOf, configPda, decodeConfig, decodePlayer, decodePending, parseEvents, decodeListing, decodeMatch, enc58, tx, Keypair, prizesPda, ixClaimWinnings, ixAtaIdempotent } };
window.dispatchEvent(new Event("stonkchain-ready"));
