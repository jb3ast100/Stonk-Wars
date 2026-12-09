// Stonk Wars on-chain client for the website (Solana Devnet).
// Builds the program's instructions by hand from the IDL (discriminators + account order),
// so the page only needs @solana/web3.js. Built to /chain.js with esbuild; see site/chain/README.md.
import { PublicKey, Transaction, TransactionInstruction, SystemProgram, ComputeBudgetProgram } from "@solana/web3.js";
import { Buffer } from "buffer";

const D = {
  rpc: "https://api.devnet.solana.com",
  chain: "solana:devnet",
  program: "FZJuCBgfpbnaHJaCL1k6or5R236eWHppPs4vcv2DhRXg",
  mint: "6ANDaDLvSHzsjYgaVL3yjWqvFaSe54ivjnwDZEcVjdbq",
  decimals: 6,
  treasury: "GCYhy4Zbq9VKNRNg1WTESQahPwPQyX9BqSiJMhuyP9FM",
  config: "HRCSWFXAZCABEa8sCC6DK3cKwTTMdjwDbtepkHTngMyz",
  catalog: "2mTb2L9TYTnxiJV7ZToSgepoqB7LbxeJg37HyjBYvLWu",
  collection: "J24U6zPApRh87WdykFMd1c36okfMr8n6K6Jt2zCdDGPw",
  vrf: "VRFzZoJdhFWL8rkvu87LpKM3RbcVezpMEc6X5GVDr7y",
  core: "CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d",
  token: "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
  ata: "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL",
};
const K = {};
const pk = (s) => new PublicKey(s);
function keys() {
  if (K.program) return K;
  for (const k of ["program", "mint", "treasury", "config", "catalog", "collection", "vrf", "core", "token", "ata"]) K[k] = pk(D[k]);
  K.system = SystemProgram.programId;
  return K;
}

// discriminators from the IDL (contracts-ci latest/stonk_wars.json)
const IX = {
  buy_starter: [45, 151, 163, 65, 234, 65, 254, 26],
  buy_packs: [136, 30, 10, 209, 228, 139, 105, 138],
  reveal: [9, 35, 59, 190, 167, 249, 76, 115],
  claim_cards: [54, 174, 156, 216, 198, 199, 206, 110],
  list_card: [113, 226, 80, 193, 197, 19, 75, 161],
  cancel_listing: [41, 183, 50, 232, 230, 233, 157, 70],
  buy_listing: [115, 149, 42, 108, 44, 49, 140, 153],
  create_match: [107, 2, 184, 145, 70, 142, 17, 165],
  join_match: [244, 8, 47, 130, 192, 59, 179, 44],
  cancel_match: [142, 136, 247, 45, 92, 112, 180, 83],
  claim_timeout: [130, 234, 45, 53, 120, 90, 86, 178],
};
const ACC = {
  Config: [155, 12, 170, 224, 30, 250, 204, 130],
  Listing: [218, 32, 50, 73, 43, 134, 26, 58],
  Pack: [244, 192, 97, 212, 134, 91, 198, 200],
  Match: [236, 63, 169, 38, 15, 56, 196, 162],
};
const ERRORS = {6000:"The dApp is paused",6001:"Math overflow",6008:"Unknown card id",6011:"The catalog has no card of a rarity a pack needs",6013:"The card collection has not been created yet",6015:"This pack has already been revealed",6016:"This pack has not been revealed yet",6017:"The randomness for this pack has not arrived yet. Try again in a few seconds",6018:"Wrong randomness account for this pack",6019:"Nothing left to claim",6020:"Card account does not match the next card in this pack",6021:"Not enough card accounts passed",6022:"Price must be above zero",6023:"The listing price changed",6024:"This NFT is not a Stonk Wars card",6025:"You do not own this card",6026:"Account mismatch",6027:"Match is not open",6028:"Match is not in progress",6029:"You cannot join your own match",6030:"This match is invite-only",6032:"The match has not timed out yet",6033:"Only a player in this match can do that"};

const u64 = (n) => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(n)); return b; };
const u16 = (n) => { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; };
const data = (name, ...parts) => Buffer.concat([Buffer.from(IX[name]), ...parts]);
const m = (pubkey, w = false, s = false) => ({ pubkey, isWritable: w, isSigner: s });
const pda = (...seeds) => PublicKey.findProgramAddressSync(seeds, keys().program)[0];
const configPda = () => pda(Buffer.from("config"));
const packPda = (owner, nonce) => pda(Buffer.from("pack"), owner.toBuffer(), u64(nonce));
const cardPda = (pack, i) => pda(Buffer.from("card"), pack.toBuffer(), u16(i));
const matchPda = (id) => pda(Buffer.from("match"), u64(id));
const vaultPda = (game) => pda(Buffer.from("vault"), game.toBuffer());
const listingPda = (asset) => pda(Buffer.from("listing"), asset.toBuffer());
const ataOf = (owner) => PublicKey.findProgramAddressSync([owner.toBuffer(), keys().token.toBuffer(), keys().mint.toBuffer()], keys().ata)[0];
const vrfNetwork = () => PublicKey.findProgramAddressSync([Buffer.from("orao-vrf-network-configuration")], keys().vrf)[0];
const vrfRequest = (seed) => PublicKey.findProgramAddressSync([Buffer.from("orao-vrf-randomness-request"), seed.toBuffer()], keys().vrf)[0];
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
const bs58 = (bytes) => new PublicKey(bytes.length === 32 ? bytes : Buffer.alloc(32)).toBase58(); // only used for 32-byte keys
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
    starterPrice: toUi(u64r(d, 169)), boosterPrice: toUi(u64r(d, 177)), boxPrice: toUi(u64r(d, 185)), boxPacks: d[193],
    mintBurnBps: d.readUInt16LE(194), tradeFeeBps: d.readUInt16LE(196), tradeFeeBurnBps: d.readUInt16LE(198),
    matchEntry: toUi(u64r(d, 200)), paused: !!d[220],
    burned: { total: toUi(u64r(d, 221)), mint: toUi(u64r(d, 229)), fees: toUi(u64r(d, 237)), matches: toUi(u64r(d, 245)), treasury: toUi(u64r(d, 253)) },
    starters: Number(u64r(d, 261)), boosters: Number(u64r(d, 269)), boxes: Number(u64r(d, 277)), cardsMinted: Number(u64r(d, 285)), trades: Number(u64r(d, 293)), volume: toUi(u64r(d, 301)), matches: Number(u64r(d, 309)),
  };
}
function decodePack(addr, d) {
  if (!eq(d, ACC.Pack)) return null;
  const n = d.readUInt32LE(83), cards = [];
  for (let i = 0; i < n; i++) cards.push(d.readUInt16LE(87 + 2 * i));
  return { address: String(addr), owner: key(d, 8), kind: d[40], nonce: d.readBigUInt64LE(41).toString(), revealed: !!d[81], packCount: d[82], cards, claimed: d.readUInt16LE(87 + 2 * n), createdAt: Number(d.readBigInt64LE(89 + 2 * n)) };
}
function decodeListing(addr, d) {
  if (!eq(d, ACC.Listing)) return null;
  return { listing: String(addr), seller: key(d, 8), asset: key(d, 40), price: toUi(u64r(d, 72)), priceRaw: u64r(d, 72).toString(), createdAt: Number(d.readBigInt64LE(80)) };
}
// Metaplex Core AssetV1: key(1) owner(32) update_authority(1 + 32) name(4+n) uri(4+n) ...
function decodeAsset(addr, d) {
  if (!d || d[0] !== 1) return null;
  const owner = key(d, 1), inColl = d[33] === 2 && key(d, 34) === D.collection;
  const nl = d.readUInt32LE(66), name = d.subarray(70, 70 + nl).toString("utf8"), ul = d.readUInt32LE(70 + nl), uri = d.subarray(74 + nl, 74 + nl + ul).toString("utf8");
  const mm = uri.match(/\/(\d+)\.json$/);
  return { asset: String(addr), owner, name, uri, card: mm ? +mm[1] : null, ours: inColl };
}

// ---------- reads ----------
async function config() { const a = await account(D.config); return decodeConfig(a.data); }
async function stonkBalance(owner) {
  const r = await rpc("getTokenAccountsByOwner", [owner, { mint: D.mint }, { encoding: "jsonParsed", commitment: "confirmed" }]);
  return r.value.reduce((s, x) => s + Number(x.account.data.parsed.info.tokenAmount.uiAmount || 0), 0);
}
async function solBalance(owner) { return (await rpc("getBalance", [owner, { commitment: "confirmed" }])).value / 1e9; }
async function programAccounts(filters) {
  const r = await rpc("getProgramAccounts", [D.program, { encoding: "base64", commitment: "confirmed", filters }]);
  return r.map((x) => ({ pubkey: x.pubkey, data: b64(x.account.data[0]) }));
}
async function myPacks(owner) {
  const L = await programAccounts([{ memcmp: { offset: 0, bytes: enc58(ACC.Pack) } }, { memcmp: { offset: 8, bytes: owner } }]);
  return L.map((x) => decodePack(x.pubkey, x.data)).filter(Boolean).sort((a, b) => a.createdAt - b.createdAt);
}
async function listings() {
  const L = (await programAccounts([{ memcmp: { offset: 0, bytes: enc58(ACC.Listing) } }])).map((x) => decodeListing(x.pubkey, x.data)).filter(Boolean);
  const A = await accounts(L.map((l) => l.asset));
  return L.map((l, i) => ({ ...l, card: (decodeAsset(l.asset, A[i] && A[i].data) || {}).card })).filter((l) => l.card != null);
}
// Cards in the wallet: Core assets owned by `owner` in the Stonk Wars collection.
// Tries getProgramAccounts on the Core program; `known` (asset addresses this browser saw minted or bought) is checked too.
async function myCards(owner, known = []) {
  const found = new Map();
  try {
    const r = await rpc("getProgramAccounts", [D.core, { encoding: "base64", commitment: "confirmed", filters: [
      { memcmp: { offset: 0, bytes: enc58([1]) } }, { memcmp: { offset: 1, bytes: owner } },
      { memcmp: { offset: 33, bytes: enc58([2, ...new PublicKey(D.collection).toBytes()]) } }] }]);
    for (const x of r) { const a = decodeAsset(x.pubkey, b64(x.account.data[0])); if (a && a.ours) found.set(a.asset, a); }
  } catch (e) { /* some RPCs refuse this scan; fall back to the known list */ }
  const rest = known.filter((a) => !found.has(a));
  if (rest.length) { const A = await accounts(rest); A.forEach((x, i) => { const a = x && decodeAsset(rest[i], x.data); if (a && a.ours && a.owner === owner) found.set(a.asset, a); }); }
  return [...found.values()];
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
function friendly(e) {
  const s = String((e && (e.message || e)) || "");
  const logs = (e && e.logs) || [];
  const mm = s.match(/custom program error: 0x([0-9a-f]+)/i) || logs.join("\n").match(/Error Number: (\d+)/);
  if (mm) { const code = mm[0].startsWith("custom") ? parseInt(mm[1], 16) : +mm[1]; if (ERRORS[code]) return ERRORS[code]; if (code === 1) return "Not enough STONK or SOL for this"; }
  if (/insufficient (funds|lamports)/i.test(s + logs.join(" "))) return "Not enough devnet SOL to pay fees and rent";
  if (/Attempt to debit an account but found no record of a prior credit/i.test(s)) return "This wallet has no devnet SOL yet";
  if (/reject|denied|cancel|declined/i.test(s)) return "Cancelled in the wallet";
  if (/blockhash/i.test(s)) return "The transaction expired before it landed. Try again";
  return s.slice(0, 160) || "Transaction failed";
}
async function send(raw) {
  try { return await rpc("sendTransaction", [Buffer.from(raw).toString("base64"), { encoding: "base64", preflightCommitment: "confirmed" }]); }
  catch (e) { const err = new Error(e.message); err.logs = e.rpc && e.rpc.data && e.rpc.data.logs; throw err; }
}
async function confirm(sig, ms = 75000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    const r = await rpc("getSignatureStatuses", [[sig]]);
    const s = r.value[0];
    if (s && s.err) { const e = new Error("Transaction failed: " + JSON.stringify(s.err)); e.txErr = s.err; const c = s.err.InstructionError && s.err.InstructionError[1] && s.err.InstructionError[1].Custom; if (c != null) e.message = "custom program error: 0x" + c.toString(16); throw e; }
    if (s && (s.confirmationStatus === "confirmed" || s.confirmationStatus === "finalized")) return sig;
    await sleep(Date.now() - t0 < 6000 ? 1200 : 2500);
  }
  throw new Error("Timed out waiting for confirmation of " + sig);
}
async function blockhash() { return (await rpc("getLatestBlockhash", [{ commitment: "confirmed" }])).value.blockhash; }
function tx(payer, ixs, bh) { const t = new Transaction({ feePayer: payer, recentBlockhash: bh }); ixs.forEach((i) => t.add(i)); return t; }
// Sign a batch with one wallet prompt, then send in order, waiting for each (claims must land in order).
async function run(wallet, ixGroups, onSent) {
  const payer = pk(wallet.address), sigs = [];
  for (let i = 0; i < ixGroups.length; i += 10) {
    const part = ixGroups.slice(i, i + 10), bh = await blockhash();
    const signed = await signAll(wallet, part.map((g) => tx(payer, g, bh)));
    for (const raw of signed) { const sig = await send(raw); await confirm(sig); fresh(); sigs.push(sig); onSent && onSent(sigs.length, ixGroups.length, sig); }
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
function ixBuyStarter(buyer, nonce) {
  const k = keys(), pack = packPda(buyer, nonce);
  return { pack, ix: new TransactionInstruction({ programId: k.program, data: data("buy_starter", u64(nonce)), keys: [
    m(buyer, true, true), m(configPda(), true), m(k.catalog), m(pack, true), m(k.mint, true), m(ataOf(buyer), true), m(k.treasury, true), m(k.token), m(k.system)] }) };
}
function ixBuyPacks(buyer, nonce, isBox, vrfTreasury) {
  const k = keys(), pack = packPda(buyer, nonce);
  return { pack, ix: new TransactionInstruction({ programId: k.program, data: data("buy_packs", u64(nonce), Buffer.from([isBox ? 1 : 0])), keys: [
    m(buyer, true, true), m(configPda(), true), m(pack, true), m(k.mint, true), m(ataOf(buyer), true), m(k.treasury, true),
    m(k.vrf), m(vrfNetwork(), true), m(vrfTreasury, true), m(vrfRequest(pack), true), m(k.token), m(k.system)] }) };
}
const ixReveal = (pack) => new TransactionInstruction({ programId: keys().program, data: data("reveal"), keys: [m(pack, true), m(keys().catalog), m(vrfRequest(pack))] });
function ixClaim(owner, pack, start, n) {
  const k = keys(), cards = []; for (let i = 0; i < n; i++) cards.push(m(cardPda(pack, start + i), true));
  return new TransactionInstruction({ programId: k.program, data: data("claim_cards", u16(n)), keys: [
    m(owner, true, true), m(configPda(), true), m(k.catalog), m(pack, true), m(k.collection, true), m(k.core), m(k.system), ...cards] });
}

// ---------- flows ----------
const PER_TX = 5;
async function vrfTreasury() { const a = await account(vrfNetwork()); return new PublicKey(a.data.subarray(40, 72)); }
const newNonce = () => Date.now() * 1000 + Math.floor(Math.random() * 1000);

// Pay for packs. kind: 'starter' | 'booster' | 'box'; qty boosters become separate packs.
async function buy(wallet, kind, qty = 1, onStep) {
  const buyer = pk(wallet.address), groups = [], packs = [];
  if (kind === "starter") { const b = ixBuyStarter(buyer, newNonce()); groups.push([b.ix]); packs.push(b.pack); }
  else {
    const vt = await vrfTreasury(), n = kind === "box" ? 1 : qty, base = newNonce();
    for (let i = 0; i < n; i++) { const b = ixBuyPacks(buyer, base + i, kind === "box", vt); groups.push([cu(300000), b.ix]); packs.push(b.pack); }
  }
  onStep && onStep("pay", 0, groups.length);
  await run(wallet, groups, (i, n) => onStep && onStep("pay", i, n));
  return packs.map(String);
}
// Wait until the VRF has answered for a pack (reveal would succeed).
async function waitRandomness(wallet, pack, ms = 90000) {
  const payer = pk(wallet.address), p = pk(pack), t0 = Date.now();
  while (Date.now() - t0 < ms) {
    const s = await simulateOk(payer, [ixReveal(p)]);
    if (s.ok) return true;
    if (!s.logs.join(" ").includes("RandomnessNotReady") && !/6017|0x1789/.test(JSON.stringify(s.err) + s.logs.join(" "))) {
      const a = await account(p); const d = a && decodePack(pack, a.data); if (d && d.revealed) return true;
      throw Object.assign(new Error("Reveal check failed"), { logs: s.logs });
    }
    await sleep(3500);
  }
  throw new Error("The randomness oracle is slow right now. Your pack is paid for; open it again from the Mint page in a minute.");
}
async function readPack(pack) { fresh(); const a = await account(pack); return a ? decodePack(pack, a.data) : null; }
// Reveal (if needed) and mint every card in the packs. Returns [{pack, cards:[card ids], assets:[addresses]}].
async function open(wallet, packAddrs, onStep) {
  const owner = pk(wallet.address), groups = [], meta = [];
  for (const addr of packAddrs) {
    const pack = pk(addr); let p = await readPack(addr);
    if (!p) continue;
    let pre = [];
    if (!p.revealed) { onStep && onStep("vrf", 0, 0); await waitRandomness(wallet, addr); p = await readPack(addr); if (!p.revealed) pre = [ixReveal(pack)]; }
    const total = p.revealed ? p.cards.length : (p.packCount || 1) * 6;
    const assets = []; for (let i = 0; i < total; i++) assets.push(cardPda(pack, i).toBase58());
    meta.push({ pack: addr, total });
    for (let i = p.claimed; i < total; i += PER_TX) { groups.push([cu(1400000), ...pre, ixClaim(owner, pack, i, Math.min(PER_TX, total - i))]); pre = []; }
  }
  onStep && onStep("claim", 0, groups.length);
  const done = new Set();
  // capture card ids before the pack account closes: read them right after the first (reveal) tx of each pack
  const ids = {};
  for (const mm of meta) { const p = await readPack(mm.pack); if (p && p.revealed) ids[mm.pack] = p.cards; }
  let gi = 0;
  const payer = owner;
  for (let i = 0; i < groups.length; i += 10) {
    const part = groups.slice(i, i + 10), bh = await blockhash();
    const signed = await signAll(wallet, part.map((g) => tx(payer, g, bh)));
    for (const raw of signed) {
      const sig = await send(raw); await confirm(sig); gi++;
      for (const mm of meta) if (!ids[mm.pack]) { const p = await readPack(mm.pack); if (p && p.revealed) ids[mm.pack] = p.cards; }
      onStep && onStep("claim", gi, groups.length);
    }
  }
  // fall back to reading the minted NFTs for any pack whose ids we missed
  const out = [];
  for (const mm of meta) {
    const assets = []; for (let i = 0; i < mm.total; i++) assets.push(cardPda(pk(mm.pack), i).toBase58());
    let cards = ids[mm.pack];
    if (!cards) { const A = await accounts(assets); cards = A.map((x, i) => (x && decodeAsset(assets[i], x.data) || {}).card); }
    out.push({ pack: mm.pack, cards, assets });
  }
  return out;
}

// ---------- exchange ----------
async function list(wallet, asset, price) {
  const k = keys(), seller = pk(wallet.address), a = pk(asset);
  const raw = BigInt(Math.round(price * 10 ** D.decimals));
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("list_card", u64(raw)), keys: [
    m(seller, true, true), m(configPda()), m(a, true), m(k.collection, true), m(listingPda(a), true), m(k.core), m(k.system)] })]]);
}
async function cancel(wallet, asset) {
  const k = keys(), seller = pk(wallet.address), a = pk(asset);
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("cancel_listing"), keys: [
    m(seller, true, true), m(configPda()), m(listingPda(a), true), m(a, true), m(k.collection, true), m(k.core), m(k.system)] })]]);
}
async function buyListing(wallet, l) {
  const k = keys(), buyer = pk(wallet.address), a = pk(l.asset), seller = pk(l.seller);
  return run(wallet, [[cu(400000), new TransactionInstruction({ programId: k.program, data: data("buy_listing", u64(BigInt(l.priceRaw))), keys: [
    m(buyer, true, true), m(configPda(), true), m(listingPda(a), true), m(seller, true), m(a, true), m(k.collection, true), m(k.mint, true),
    m(ataOf(buyer), true), m(ataOf(seller), true), m(k.treasury, true), m(k.core), m(k.token), m(k.ata), m(k.system)] })]]);
}

// ---------- live PvP escrow (25 STONK each; the game server settles) ----------
function decodeMatch(addr, d) {
  if (!eq(d, ACC.Match)) return null;
  const dflt = "11111111111111111111111111111111", b = key(d, 48), inv = key(d, 80);
  return { match: String(addr), matchId: d.readBigUInt64LE(8).toString(), playerA: key(d, 16), playerB: b === dflt ? null : b, invited: inv === dflt ? null : inv,
    entry: toUi(u64r(d, 112)), status: d[120] === 0 ? "open" : "active", createdAt: Number(d.readBigInt64LE(121)), startedAt: Number(d.readBigInt64LE(129)) };
}
async function readMatch(matchId) { const g = matchPda(matchId), a = await account(g); return a ? decodeMatch(g, a.data) : null; }
async function openMatches() {
  const L = await programAccounts([{ memcmp: { offset: 0, bytes: enc58(ACC.Match) } }, { memcmp: { offset: 120, bytes: enc58([0]) } }]);
  return L.map((x) => decodeMatch(x.pubkey, x.data)).filter(Boolean);
}
// Player A stakes the entry. invited: a wallet address for a private match, or null for an open one. Returns the match id.
async function createMatch(wallet, invited = null, matchId = newNonce()) {
  const k = keys(), a = pk(wallet.address), g = matchPda(matchId);
  await run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("create_match", u64(matchId), (invited ? pk(invited) : PublicKey.default).toBuffer()), keys: [
    m(a, true, true), m(configPda()), m(g, true), m(vaultPda(g), true), m(k.mint), m(ataOf(a), true), m(k.token), m(k.system)] })]]);
  return String(matchId);
}
async function joinMatch(wallet, matchId) {
  const k = keys(), b = pk(wallet.address), g = matchPda(matchId);
  return run(wallet, [[new TransactionInstruction({ programId: k.program, data: data("join_match"), keys: [
    m(b, false, true), m(configPda()), m(g, true), m(vaultPda(g), true), m(k.mint), m(ataOf(b), true), m(k.token)] })]]);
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
    m(me, false, true), m(configPda()), m(g, true), m(A, true), m(vaultPda(g), true), m(k.mint), m(ataOf(A), true), m(ataOf(B), true), m(k.token)] })]]);
}

window.StonkChain = { fresh, rpcUrl, createMatch, joinMatch, cancelMatch, claimTimeout, readMatch, openMatches, D, config, stonkBalance, solBalance, myPacks, myCards, listings, buy, open, readPack, list, cancel, buyListing, friendly,
  _test: { matchPda, vaultPda, decodeMatch, ixBuyStarter, ixBuyPacks, ixReveal, ixClaim, packPda, cardPda, listingPda, ataOf, vrfNetwork, vrfRequest, configPda, decodeConfig, decodePack, decodeListing, decodeAsset, enc58, tx } };
window.dispatchEvent(new Event("stonkchain-ready"));
