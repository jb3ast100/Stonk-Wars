// The server's view of the Stonk Wars program on devnet: reads players and matches, and settles results.
// The server key is the program's settle_authority: only it can report who won.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Connection, Keypair, PublicKey, Transaction, TransactionInstruction, SystemProgram, ComputeBudgetProgram } from "@solana/web3.js";

const here = path.dirname(fileURLToPath(import.meta.url));
export const PROGRAM = new PublicKey(process.env.PROGRAM_ID || "FZJuCBgfpbnaHJaCL1k6or5R236eWHppPs4vcv2DhRXg");
export const MINT = new PublicKey(process.env.STONK_MINT || "6ANDaDLvSHzsjYgaVL3yjWqvFaSe54ivjnwDZEcVjdbq");
const TOKEN = new PublicKey("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
const ATA = new PublicKey("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
const DECIMALS = 6;
const SETTLE_MATCH = Buffer.from([71, 124, 117, 96, 191, 217, 116, 24]);
const PLAYER_DISC = Buffer.from([205, 222, 112, 7, 165, 155, 206, 218]);
const MATCH_DISC = Buffer.from([236, 63, 169, 38, 15, 56, 196, 162]);

export const conn = new Connection(process.env.RPC_URL || "https://api.devnet.solana.com", "confirmed");
let server = null;
export function serverKey() {
  if (server) return server;
  const p = process.env.SERVER_KEYPAIR;
  if (!p) throw new Error("SERVER_KEYPAIR is not set");
  server = Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(p, "utf8"))));
  return server;
}

const pda = (...seeds) => PublicKey.findProgramAddressSync(seeds, PROGRAM)[0];
const u64 = (n) => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(n)); return b; };
export const configPda = () => pda(Buffer.from("config"));
export const playerPda = (o) => pda(Buffer.from("player"), new PublicKey(o).toBuffer());
export const matchPda = (id) => pda(Buffer.from("match"), u64(id));
export const vaultPda = (g) => pda(Buffer.from("vault"), g.toBuffer());
export const prizesPda = () => pda(Buffer.from("prizes"));
export const ataOf = (o) => PublicKey.findProgramAddressSync([new PublicKey(o).toBuffer(), TOKEN.toBuffer(), MINT.toBuffer()], ATA)[0];

// on-chain card id -> game card key (same file the website uses)
const catalog = JSON.parse(fs.readFileSync(process.env.CATALOG || path.resolve(here, "../site/chain/catalog.json"), "utf8"));
export const KEYS = catalog.cards.map((c) => c.key);

export async function readPlayer(owner) {
  const a = await conn.getAccountInfo(playerPda(owner), "confirmed");
  if (!a || !a.data.subarray(0, 8).equals(PLAYER_DISC)) return null;
  const d = a.data, owned = {};
  for (let i = 0; i < KEYS.length && i < 200; i++) { const n = d.readUInt16LE(88 + 2 * i); if (n) owned[KEYS[i]] = n; }
  const ul = d.readUInt32LE(489);
  return { username: d.subarray(493, 493 + ul).toString("utf8"), owned, unclaimed: d.length >= 537 ? Number(d.readBigUInt64LE(529)) / 10 ** DECIMALS : 0 };
}

export async function stonkBalance(owner) {
  const r = await conn.getTokenAccountBalance(ataOf(owner), "confirmed").catch(() => null);
  return r ? Number(r.value.uiAmount || 0) : 0;
}

export async function readMatch(id) {
  const a = await conn.getAccountInfo(matchPda(id), "confirmed");
  if (!a || !a.data.subarray(0, 8).equals(MATCH_DISC)) return null;
  const d = a.data, k = (o) => new PublicKey(d.subarray(o, o + 32)).toBase58(), dflt = PublicKey.default.toBase58();
  return { id: d.readBigUInt64LE(8).toString(), playerA: k(16), playerB: k(48) === dflt ? null : k(48), invited: k(80) === dflt ? null : k(80),
    entry: Number(d.readBigUInt64LE(112)) / 10 ** DECIMALS, status: d[120] === 0 ? "open" : "active" };
}

export async function readConfig() {
  const a = await conn.getAccountInfo(configPda(), "confirmed");
  const d = a.data, k = (o) => new PublicKey(d.subarray(o, o + 32));
  return { settleAuthority: k(40), treasury: k(105), matchEntry: Number(d.readBigUInt64LE(200)) / 10 ** DECIMALS };
}

/** Report the result on-chain: 0 = A won, 1 = B won, 2 = draw (refund both). Returns the signature. */
export async function settle(matchId, playerA, playerB, result) {
  const kp = serverKey(), cfg = await readConfig();
  if (!cfg.settleAuthority.equals(kp.publicKey)) throw new Error(`server key ${kp.publicKey.toBase58()} is not the settle authority (${cfg.settleAuthority.toBase58()})`);
  const A = new PublicKey(playerA), B = new PublicKey(playerB), game = matchPda(matchId);
  const m = (pubkey, w = false, s = false) => ({ pubkey, isWritable: w, isSigner: s });
  const ix = new TransactionInstruction({ programId: PROGRAM, data: Buffer.concat([SETTLE_MATCH, Buffer.from([result])]), keys: [
    m(kp.publicKey, true, true), m(configPda(), true), m(game, true), m(A, true), m(playerPda(A), true), m(playerPda(B), true),
    m(vaultPda(game), true), m(MINT, true), m(ataOf(A), true), m(ataOf(B), true), m(cfg.treasury, true), m(prizesPda(), true), m(TOKEN), m(SystemProgram.programId)] });
  const tx = new Transaction().add(ComputeBudgetProgram.setComputeUnitPrice({ microLamports: 20000 }), ix);
  const { blockhash, lastValidBlockHeight } = await conn.getLatestBlockhash("confirmed");
  tx.recentBlockhash = blockhash; tx.feePayer = kp.publicKey; tx.sign(kp);
  const sig = await conn.sendRawTransaction(tx.serialize(), { maxRetries: 5 });
  const r = await conn.confirmTransaction({ signature: sig, blockhash, lastValidBlockHeight }, "confirmed");
  if (r.value.err) throw new Error("settle failed: " + JSON.stringify(r.value.err));
  return sig;
}
