#!/usr/bin/env node
// End-to-end check on devnet with the free block-hash randomness:
// create accounts, buy a starter deck and a booster (cards land in the on-chain inventory),
// sell a card on the exchange, and play one escrowed ranked match. Prints SOL spent per step
// and the burn counter before and after.
//
//   KEYPAIR=path/to/admin.json node scripts/smoke-devnet.mjs
import fs from "node:fs";
import path from "node:path";
import { Keypair, LAMPORTS_PER_SOL, PublicKey, SystemProgram, Transaction } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID, ASSOCIATED_TOKEN_PROGRAM_ID, getAssociatedTokenAddressSync, getOrCreateAssociatedTokenAccount, transfer, getAccount } from "@solana/spl-token";
import { SYSVAR_SLOT_HASHES_PUBKEY } from "@solana/web3.js";
import anchor from "@anchor-lang/core";
import { BN, addresses, contractsDir, readDeployment, setup, sleep } from "./common.mjs";

const dep = readDeployment();
if (!dep.stonk_mint) throw new Error("run setup-devnet.mjs first");
const { connection, provider, program, wallet } = setup();
const A = addresses(program.programId);
const mint = new PublicKey(dep.stonk_mint);
const treasury = new PublicKey(dep.treasury);
const D = 10 ** dep.stonk_decimals;
const fmt = (raw) => (Number(raw.toString()) / D).toLocaleString("en-US");
const catalog = JSON.parse(fs.readFileSync(path.join(contractsDir, "catalog.json"), "utf8"));
const RARITY = ["Common", "Uncommon", "Rare", "Epic", "Legendary"];
const report = { steps: [] };
const me = wallet.publicKey;
const sol = async (pk) => (await connection.getBalance(pk, "confirmed")) / LAMPORTS_PER_SOL;
let solMark = await sol(me);
const step = async (name, extra = {}) => {
  const now = await sol(me);
  const spent = +(solMark - now).toFixed(6);
  solMark = now;
  console.log("✓", name, `(admin SOL spent ${spent})`, Object.keys(extra).length ? JSON.stringify(extra) : "");
  report.steps.push({ name, admin_sol_spent: spent, ...extra });
};
async function retry(fn, tries = 5) {
  for (let i = 0; ; i++) {
    try { return await fn(); } catch (e) {
      if (i >= tries - 1 || !/429|Too Many|blockhash|timed out/i.test(String(e))) throw e;
      await sleep(2000 * (i + 1));
    }
  }
}

const cfg0 = await program.account.config.fetch(A.config);
const supply0 = (await connection.getTokenSupply(mint)).value.amount;
report.before = { total_burned: fmt(cfg0.totalBurned), supply: fmt(supply0) };
const myAta = getAssociatedTokenAddressSync(mint, me);
const nonceBase = Date.now();

async function ensurePlayer(kp, username) {
  const player = A.player(kp.publicKey);
  if (await connection.getAccountInfo(player)) return player;
  await retry(() =>
    program.methods.createPlayer(username)
      .accountsPartial({ owner: kp.publicKey, player, nameRecord: A.name(username), systemProgram: SystemProgram.programId })
      .signers(kp === wallet ? [] : [kp]).rpc());
  return player;
}
const count = (p, id) => p.cards[id];

// ---- account
await ensurePlayer(wallet, "stonk_admin");
let p0 = await program.account.player.fetch(A.player(me));
await step("admin account ready", { username: p0.username, record: `${p0.wins}-${p0.losses}-${p0.draws}` });

// ---- starter deck
await retry(() => program.methods.buyStarter()
  .accountsPartial({ buyer: me, config: A.config, catalog: A.catalog, player: A.player(me), stonkMint: mint, buyerToken: myAta, treasury, tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId })
  .rpc());
let p1 = await program.account.player.fetch(A.player(me));
for (const id of catalog.starter) {
  if (count(p1, id) < count(p0, id) + 1) throw new Error(`starter card ${id} missing from inventory`);
}
if (p1.cardsOwned - p0.cardsOwned !== 35) throw new Error("starter did not add 35 cards");
await step("bought starter deck (100 STONK), 35 cards in inventory", {
  cards: catalog.starter.map((id) => `${catalog.cards[id].name} (${RARITY[catalog.cards[id].rarity]})`),
});

// ---- booster: pay now, cards come from the hash of the purchase block, revealed one block later
const parser = new anchor.EventParser(program.programId, new anchor.BorshCoder(program.idl));
await retry(() => program.methods.buyPacks(false)
  .accountsPartial({
    buyer: me, config: A.config, player: A.player(me), stonkMint: mint, buyerToken: myAta, treasury,
    tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId,
  }).rpc());
let boosterCards = null;
for (let i = 0; i < 30 && !boosterCards; i++) {
  try {
    const sig = await program.methods.reveal()
      .accountsPartial({ player: A.player(me), config: A.config, catalog: A.catalog, slotHashes: SYSVAR_SLOT_HASHES_PUBKEY })
      .rpc({ commitment: "confirmed" });
    let tx = null;
    for (let j = 0; j < 20 && !tx; j++) {
      tx = await connection.getTransaction(sig, { commitment: "confirmed", maxSupportedTransactionVersion: 0 });
      if (!tx) await sleep(500); // RPC can lag just after confirmation
    }
    if (!tx) throw new Error("reveal transaction not found: " + sig);
    for (const ev of parser.parseLogs(tx.meta.logMessages)) {
      if (ev.name === "revealed" || ev.name === "Revealed") boosterCards = ev.data.cards;
    }
    // A RevealRetargeted event means the block was too old; loop and reveal again.
  } catch (e) {
    if (!/RandomnessNotReady|429|Too Many/.test(String(e))) throw e;
  }
  if (!boosterCards) await sleep(1000);
}
if (!boosterCards) throw new Error("booster was not revealed within 30 tries");
const r = boosterCards.map((id) => catalog.cards[id].rarity);
if (!(r[0] === 0 && r[1] === 0 && r[2] === 0 && r[3] === 0 && r[4] === 1 && r[5] >= 1)) throw new Error("booster slot layout wrong: " + r);
const p2 = await program.account.player.fetch(A.player(me));
if (p2.cardsOwned - p1.cardsOwned !== 6) throw new Error("booster did not add 6 cards");
for (const id of boosterCards) if (count(p2, id) < 1) throw new Error(`booster card ${id} missing from inventory`);
await step("bought and revealed a booster (20 STONK): 6 cards in inventory, no deposit, no VRF fee", {
  cards: boosterCards.map((id) => `${catalog.cards[id].name} (${RARITY[catalog.cards[id].rarity]})`),
});

// ---- second player: funds + account
const buyer = Keypair.generate();
await provider.sendAndConfirm(new Transaction().add(SystemProgram.transfer({ fromPubkey: me, toPubkey: buyer.publicKey, lamports: 0.05 * LAMPORTS_PER_SOL })));
const buyerAta = await getOrCreateAssociatedTokenAccount(connection, wallet, mint, buyer.publicKey);
await transfer(connection, wallet, myAta, buyerAta.address, me, 500 * D);
await ensurePlayer(buyer, `tester_${String(nonceBase).slice(-8)}`);
await step("second test player created and funded (0.05 SOL, 500 STONK)");

// ---- exchange: list one copy of a starter card, sell it
const cardId = catalog.starter[0];
const price = new BN(100 * D);
await retry(() => program.methods.listCards(new BN(nonceBase), cardId, 1, price)
  .accountsPartial({ seller: me, config: A.config, sellerPlayer: A.player(me), listing: A.listing(me, nonceBase), systemProgram: SystemProgram.programId })
  .rpc());
await step("listed 1 card for 100 STONK", { card: catalog.cards[cardId].name });
const sellerBefore = (await getAccount(connection, myAta)).amount;
await retry(() => program.methods.buyListing(1, price)
  .accountsPartial({
    buyer: buyer.publicKey, config: A.config, buyerPlayer: A.player(buyer.publicKey), listing: A.listing(me, nonceBase), seller: me,
    stonkMint: mint, buyerToken: buyerAta.address, sellerToken: myAta, treasury,
    tokenProgram: TOKEN_PROGRAM_ID, associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId,
  }).signers([buyer]).rpc());
const sellerAfter = (await getAccount(connection, myAta)).amount;
const bp = await program.account.player.fetch(A.player(buyer.publicKey));
if (bp.cards[cardId] !== 1) throw new Error("buyer did not receive the card");
await step("sold card", { seller_received: fmt(sellerAfter - sellerBefore) });

// ---- ranked match: admin vs buyer. The game server reports the result; the winner is credited
// 45 STONK and claims it from the prize pool. If the settle authority is a separate game-server key
// (not the admin running this script), the match is cancelled before anyone joins instead.
const matchId = new BN(nonceBase);
const game = A.match(matchId);
const vault = A.vault(game);
const cfgM = await program.account.config.fetch(A.config);
await retry(() => program.methods.createMatch(matchId, PublicKey.default)
  .accountsPartial({ playerA: me, config: A.config, playerAAccount: A.player(me), game, vault, stonkMint: mint, playerAToken: myAta, tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId })
  .rpc());
if (!cfgM.settleAuthority.equals(me)) {
  await retry(() => program.methods.cancelMatch()
    .accountsPartial({ playerA: me, config: A.config, game, vault, stonkMint: mint, playerAToken: myAta, tokenProgram: TOKEN_PROGRAM_ID })
    .rpc());
  await step("match created and cancelled (settling is the game server's job)");
} else {
  await retry(() => program.methods.joinMatch()
    .accountsPartial({ playerB: buyer.publicKey, playerBAccount: A.player(buyer.publicKey), config: A.config, game, vault, stonkMint: mint, playerBToken: buyerAta.address, tokenProgram: TOKEN_PROGRAM_ID })
    .signers([buyer]).rpc());
  const beforeSettle = (await getAccount(connection, myAta)).amount;
  await retry(() => program.methods.settleMatch(0)
    .accountsPartial({
      settleAuthority: me, config: A.config, game, playerA: me, playerAAccount: A.player(me), playerBAccount: A.player(buyer.publicKey),
      vault, stonkMint: mint, playerAToken: myAta, playerBToken: buyerAta.address, treasury, prizes: A.prizes,
      tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId,
    }).rpc());
  await retry(() => program.methods.claimWinnings()
    .accountsPartial({ owner: me, config: A.config, player: A.player(me), prizes: A.prizes, stonkMint: mint, ownerToken: myAta, tokenProgram: TOKEN_PROGRAM_ID })
    .rpc());
  const afterSettle = (await getAccount(connection, myAta)).amount;
  const pa = await program.account.player.fetch(A.player(me));
  const pb = await program.account.player.fetch(A.player(buyer.publicKey));
  if (pa.wins !== p0.wins + 1 || pb.losses !== 1) throw new Error("W-L-D not recorded");
  if (afterSettle - beforeSettle !== BigInt(45 * D)) throw new Error("winner did not receive 45 after claiming");
  await step("ranked match settled and winnings claimed", {
    winner_received: fmt(afterSettle - beforeSettle),
    admin_record: `${pa.wins}-${pa.losses}-${pa.draws}`,
    opponent_record: `${pb.wins}-${pb.losses}-${pb.draws}`,
  });
}

const cfg1 = await program.account.config.fetch(A.config);
const supply1 = (await connection.getTokenSupply(mint)).value.amount;
report.after = {
  total_burned: fmt(cfg1.totalBurned),
  burned_from_mints: fmt(cfg1.burnedFromMints),
  burned_from_trades: fmt(cfg1.burnedFromTrades),
  burned_from_matches: fmt(cfg1.burnedFromMatches),
  total_to_treasury: fmt(cfg1.totalToTreasury),
  supply: fmt(supply1),
};
report.burned_this_run = fmt(new BN(cfg1.totalBurned).sub(new BN(cfg0.totalBurned)));
report.expected_burn_this_run = "65 (50 starter + 10 booster + 5 trade + 0 match)";
console.log(JSON.stringify(report, null, 2));
if (report.burned_this_run !== "65") throw new Error("burn total off: " + report.burned_this_run);
