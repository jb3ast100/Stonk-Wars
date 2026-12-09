#!/usr/bin/env node
// End-to-end check on devnet with the real ORAO VRF and Metaplex Core:
// buy a starter deck and mint it, buy a booster and reveal it, list + sell a card,
// and play one escrowed match. Prints the burn counter before and after.
//
//   KEYPAIR=path/to/admin.json node scripts/smoke-devnet.mjs
import { Keypair, LAMPORTS_PER_SOL, PublicKey, SystemProgram, Transaction, ComputeBudgetProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID, ASSOCIATED_TOKEN_PROGRAM_ID, getAssociatedTokenAddressSync, getOrCreateAssociatedTokenAccount, transfer, getAccount } from "@solana/spl-token";
import { Orao, networkStateAccountAddress, randomnessAccountAddress, PROGRAM_ID as VRF_ID } from "@orao-network/solana-vrf";
import { BN, CORE_PROGRAM_ID, addresses, readDeployment, setup, sleep } from "./common.mjs";

const dep = readDeployment();
if (!dep.stonk_mint) throw new Error("run setup-devnet.mjs first");
const { connection, provider, program, wallet } = setup();
const A = addresses(program.programId);
const mint = new PublicKey(dep.stonk_mint);
const treasury = new PublicKey(dep.treasury);
const D = 10 ** dep.stonk_decimals;
const fmt = (raw) => (Number(raw.toString()) / D).toLocaleString("en-US");
const cu = ComputeBudgetProgram.setComputeUnitLimit({ units: 1_400_000 });
const report = { steps: [] };
const step = (name, extra = {}) => {
  console.log("✓", name, Object.keys(extra).length ? JSON.stringify(extra) : "");
  report.steps.push({ name, ...extra });
};

const cfg0 = await program.account.config.fetch(A.config);
const supply0 = (await connection.getTokenSupply(mint)).value.amount;
report.before = { total_burned: fmt(cfg0.totalBurned), supply: fmt(supply0) };

const me = wallet.publicKey;
const myAta = getAssociatedTokenAddressSync(mint, me);
const nonceBase = Date.now();

import fs from "node:fs";
import path from "node:path";
import { contractsDir } from "./common.mjs";
const catalog = JSON.parse(fs.readFileSync(path.join(contractsDir, "catalog.json"), "utf8"));
const RARITY = ["Common", "Uncommon", "Rare", "Epic", "Legendary"];

// Check every minted NFT: owned by `owner`, in our collection, name and URI match the expected card id.
async function verifyCards(assets, cardIds, owner) {
  const infos = [];
  for (let i = 0; i < assets.length; i += 100) infos.push(...(await connection.getMultipleAccountsInfo(assets.slice(i, i + 100))));
  const shown = [];
  infos.forEach((info, i) => {
    if (!info || !info.owner.equals(CORE_PROGRAM_ID)) throw new Error(`card ${i} not minted`);
    const d = info.data;
    if (!new PublicKey(d.subarray(1, 33)).equals(owner)) throw new Error(`card ${i} has wrong owner`);
    if (d[33] !== 2 || !new PublicKey(d.subarray(34, 66)).equals(new PublicKey(dep.collection))) throw new Error(`card ${i} not in collection`);
    const nameLen = d.readUInt32LE(66);
    const name = d.subarray(70, 70 + nameLen).toString("utf8");
    const uriLen = d.readUInt32LE(70 + nameLen);
    const uri = d.subarray(74 + nameLen, 74 + nameLen + uriLen).toString("utf8");
    const want = catalog.cards[cardIds[i]];
    if (name !== want.name || !uri.endsWith(`/${want.id}.json`)) throw new Error(`card ${i}: got ${name} ${uri}, want ${want.name} #${want.id}`);
    shown.push(`${want.name} (${RARITY[want.rarity]})`);
  });
  return shown;
}

async function claimAll(owner, signer, pack, total) {
  for (let i = 0; i < total; i += 5) {
    const n = Math.min(5, total - i);
    const cards = Array.from({ length: n }, (_, k) => ({ pubkey: A.card(pack, i + k), isSigner: false, isWritable: true }));
    const b = program.methods
      .claimCards(n)
      .accountsPartial({ owner, config: A.config, catalog: A.catalog, pack, collection: new PublicKey(dep.collection), coreProgram: CORE_PROGRAM_ID, systemProgram: SystemProgram.programId })
      .remainingAccounts(cards)
      .preInstructions([cu]);
    await (signer ? b.signers([signer]) : b).rpc();
  }
  return Array.from({ length: total }, (_, i) => A.card(pack, i));
}

// ---- starter deck
const starterNonce = nonceBase;
const starterPack = A.pack(me, starterNonce);
await program.methods
  .buyStarter(new BN(starterNonce))
  .accountsPartial({ buyer: me, config: A.config, catalog: A.catalog, pack: starterPack, stonkMint: mint, buyerToken: myAta, treasury, tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId })
  .rpc();
step("bought starter deck (100 STONK)");
const starterIds = (await program.account.pack.fetch(starterPack)).cards;
const starterCards = await claimAll(me, null, starterPack, 35);
const starterShown = await verifyCards(starterCards, starterIds, me);
step("minted and verified 35 starter cards", { cards: starterShown });

// ---- booster with the real ORAO VRF
const vrf = new Orao(provider);
const ns = await vrf.getNetworkState();
const boosterNonce = nonceBase + 1;
const boosterPack = A.pack(me, boosterNonce);
const vrfRequest = randomnessAccountAddress(boosterPack.toBuffer());
await program.methods
  .buyPacks(new BN(boosterNonce), false)
  .accountsPartial({
    buyer: me, config: A.config, pack: boosterPack, stonkMint: mint, buyerToken: myAta, treasury,
    vrfProgram: VRF_ID, vrfNetworkState: networkStateAccountAddress(), vrfTreasury: ns.config.treasury, vrfRequest,
    tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId,
  })
  .rpc();
step("bought booster (20 STONK), VRF requested", { vrf_request: vrfRequest.toBase58() });
let revealed = false;
for (let i = 0; i < 30 && !revealed; i++) {
  try {
    await program.methods.reveal().accountsPartial({ pack: boosterPack, catalog: A.catalog, vrfRequest }).rpc();
    revealed = true;
  } catch (e) {
    if (!String(e).includes("RandomnessNotReady")) throw e;
    await sleep(2000);
  }
}
if (!revealed) throw new Error("VRF did not fulfil within 60s");
const boosterCards = (await program.account.pack.fetch(boosterPack)).cards;
step("revealed booster", { card_ids: boosterCards });
const boosterAssets = await claimAll(me, null, boosterPack, 6);
const boosterShown = await verifyCards(boosterAssets, boosterCards, me);
const r = boosterCards.map((id) => catalog.cards[id].rarity);
if (!(r[0] === 0 && r[1] === 0 && r[2] === 0 && r[3] === 0 && r[4] === 1 && r[5] >= 1)) throw new Error("booster slot layout wrong: " + r);
step("minted and verified 6 booster cards", { cards: boosterShown });

// ---- exchange: list a starter card, sell it to a second wallet
const buyer = Keypair.generate();
await provider.sendAndConfirm(new Transaction().add(SystemProgram.transfer({ fromPubkey: me, toPubkey: buyer.publicKey, lamports: 0.1 * LAMPORTS_PER_SOL })));
const buyerAta = await getOrCreateAssociatedTokenAccount(connection, wallet, mint, buyer.publicKey);
await transfer(connection, wallet, myAta, buyerAta.address, me, 500 * D);
const card = starterCards[0];
const price = new BN(100 * D);
await program.methods
  .listCard(price)
  .accountsPartial({ seller: me, config: A.config, asset: card, collection: new PublicKey(dep.collection), listing: A.listing(card), coreProgram: CORE_PROGRAM_ID, systemProgram: SystemProgram.programId })
  .rpc();
step("listed card for 100 STONK", { asset: card.toBase58() });
const sellerBefore = (await getAccount(connection, myAta)).amount;
await program.methods
  .buyListing(price)
  .accountsPartial({
    buyer: buyer.publicKey, config: A.config, listing: A.listing(card), seller: me, asset: card, collection: new PublicKey(dep.collection),
    stonkMint: mint, buyerToken: buyerAta.address, sellerToken: myAta, treasury, coreProgram: CORE_PROGRAM_ID,
    tokenProgram: TOKEN_PROGRAM_ID, associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId,
  })
  .signers([buyer])
  .rpc();
const sellerAfter = (await getAccount(connection, myAta)).amount;
step("sold card", { seller_received: fmt(sellerAfter - sellerBefore) });

// ---- live match: me vs buyer, server (admin on devnet) reports me as winner
const matchId = new BN(nonceBase);
const game = A.match(matchId);
const vault = A.vault(game);
await program.methods
  .createMatch(matchId, PublicKey.default)
  .accountsPartial({ playerA: me, config: A.config, game, vault, stonkMint: mint, playerAToken: myAta, tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId })
  .rpc();
await program.methods
  .joinMatch()
  .accountsPartial({ playerB: buyer.publicKey, config: A.config, game, vault, stonkMint: mint, playerBToken: buyerAta.address, tokenProgram: TOKEN_PROGRAM_ID })
  .signers([buyer])
  .rpc();
step("match created and joined (25 STONK each)");
const beforeSettle = (await getAccount(connection, myAta)).amount;
await program.methods
  .settleMatch(0)
  .accountsPartial({ settleAuthority: me, config: A.config, game, playerA: me, vault, stonkMint: mint, playerAToken: myAta, playerBToken: buyerAta.address, treasury, tokenProgram: TOKEN_PROGRAM_ID })
  .rpc();
const afterSettle = (await getAccount(connection, myAta)).amount;
step("match settled", { winner_received: fmt(afterSettle - beforeSettle) });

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
