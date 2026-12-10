#!/usr/bin/env node
// One-time (and re-runnable) devnet setup after `solana program deploy`:
//   1. creates a test STONK mint (6 decimals) and mints test STONK to the admin
//   2. creates the treasury token account
//   3. initializes the program config (prices, fee splits, match settings)
//   4. uploads the card catalog and starter deck from catalog.json
// Writes the addresses to deployments/devnet.json.
//
//   KEYPAIR=path/to/admin.json node scripts/setup-devnet.mjs
import fs from "node:fs";
import path from "node:path";
import { Keypair, LAMPORTS_PER_SOL, PublicKey, SystemProgram, Transaction, sendAndConfirmTransaction } from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  createMint,
  createAccount,
  getOrCreateAssociatedTokenAccount,
  mintTo,
} from "@solana/spl-token";
import { BN, addresses, contractsDir, readDeployment, setup, writeDeployment } from "./common.mjs";

const DECIMALS = 6;
const D = new BN(10).pow(new BN(DECIMALS));
const stonk = (n) => new BN(n).mul(D);

const { connection, program, wallet } = setup();
const admin = wallet.publicKey;
const A = addresses(program.programId);
const dep = readDeployment();
const catalog = JSON.parse(fs.readFileSync(path.join(contractsDir, "catalog.json"), "utf8"));
const META_BASE = process.env.META_BASE || "https://raw.githubusercontent.com/jb3ast100/stonk-wars/contracts/contracts/metadata/";

console.log("program", program.programId.toBase58(), "admin", admin.toBase58());

// If the program is already initialized, its config is the source of truth for mint and treasury.
const live = await program.account.config.fetchNullable(A.config);
if (live) {
  dep.stonk_mint = live.stonkMint.toBase58();
  dep.treasury = live.treasury.toBase58();
}

// 1. test STONK
let mint = dep.stonk_mint ? new PublicKey(dep.stonk_mint) : null;
if (!mint || !(await connection.getAccountInfo(mint))) {
  mint = await createMint(connection, wallet, admin, null, DECIMALS, Keypair.generate(), undefined, TOKEN_PROGRAM_ID);
  console.log("created test STONK mint", mint.toBase58());
}
const adminAta = await getOrCreateAssociatedTokenAccount(connection, wallet, mint, admin);
if (adminAta.amount < BigInt(stonk(1_000_000).toString())) {
  await mintTo(connection, wallet, mint, adminAta.address, admin, BigInt(stonk(100_000_000).toString()));
  console.log("minted 100,000,000 test STONK to admin");
}

// 2. treasury token account (a separate account so fees are easy to see)
let treasury = dep.treasury ? new PublicKey(dep.treasury) : null;
if (!treasury || !(await connection.getAccountInfo(treasury))) {
  treasury = await createAccount(connection, wallet, mint, admin, Keypair.generate());
  console.log("created treasury token account", treasury.toBase58());
}

const settleAuthority = new PublicKey(process.env.SETTLE_AUTHORITY || dep.settle_authority || admin);
const params = {
  settleAuthority,
  starterPrice: stonk(100),
  boosterPrice: stonk(20),
  boxPrice: stonk(432),
  boxPacks: 24,
  mintBurnBps: 5000,
  tradeFeeBps: 1000,
  tradeFeeBurnBps: 5000,
  matchEntry: stonk(25),
  matchRakeBps: 1000,
  matchRakeBurnBps: 0, // Jon: all 5 STONK house take goes to the treasury
  matchTimeoutSecs: new BN(2 * 60 * 60),
  baseUri: META_BASE,
};

// 3. config
if (!live) {
  await program.methods
    .initialize(params)
    .accountsPartial({
      admin,
      config: A.config,
      catalog: A.catalog,
      stonkMint: mint,
      treasury,
      tokenProgram: TOKEN_PROGRAM_ID,
      systemProgram: SystemProgram.programId,
    })
    .rpc();
  console.log("initialized config");
} else {
  await program.methods.updateConfig(params).accountsPartial({ admin, config: A.config }).rpc();
  console.log("updated config");
}

// 4. catalog
const cards = catalog.cards.map((c) => ({ rarity: c.rarity, name: c.name }));
const onchain = await program.account.catalog.fetch(A.catalog);
const same =
  onchain.cards.length === cards.length &&
  onchain.cards.every((c, i) => c.rarity === cards[i].rarity && c.name === cards[i].name);
if (!same) {
  for (let i = 0; i < cards.length; i += 12) {
    await program.methods
      .setCards(i, cards.slice(i, i + 12))
      .accountsPartial({ admin, config: A.config, catalog: A.catalog })
      .rpc();
  }
  console.log(`uploaded ${cards.length} cards`);
}
const edit = { admin, config: A.config, catalog: A.catalog };
await program.methods.setStarter(catalog.starter).accountsPartial(edit).rpc();
const o = catalog.wild_odds_bps;
await program.methods.setWildOdds([o.uncommon, o.rare, o.epic, o.legendary]).accountsPartial(edit).rpc();
console.log("starter deck and wild odds set");

// 5. prize pool: match winnings wait here until the winner claims them
if (!(await connection.getAccountInfo(A.prizes))) {
  await program.methods
    .initPrizePool()
    .accountsPartial({ admin, config: A.config, stonkMint: mint, prizes: A.prizes, tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId })
    .rpc();
  console.log("created prize pool", A.prizes.toBase58());
}

// 6. a separate game-server settle key pays its own settle fees (and the winner's small rent top-up)
if (!settleAuthority.equals(admin)) {
  const bal = await connection.getBalance(settleAuthority, "confirmed");
  if (bal < 0.2 * LAMPORTS_PER_SOL) {
    const t = new Transaction().add(SystemProgram.transfer({ fromPubkey: admin, toPubkey: settleAuthority, lamports: 0.5 * LAMPORTS_PER_SOL }));
    await sendAndConfirmTransaction(connection, t, [wallet]);
    console.log("sent 0.5 SOL to the settle authority", settleAuthority.toBase58());
  }
}

let cfg = await program.account.config.fetch(A.config);

const out = {
  cluster: "devnet",
  rpc: "https://api.devnet.solana.com",
  program_id: program.programId.toBase58(),
  stonk_mint: mint.toBase58(),
  stonk_decimals: DECIMALS,
  token_program: TOKEN_PROGRAM_ID.toBase58(),
  treasury: treasury.toBase58(),
  config: A.config.toBase58(),
  catalog: A.catalog.toBase58(),
  admin: admin.toBase58(),
  settle_authority: cfg.settleAuthority.toBase58(),
  prize_pool: A.prizes.toBase58(),
  randomness: "slot-hashes (hash of the purchase block, revealed one block later)",
  updated_at: new Date().toISOString(),
};
writeDeployment(out);
console.log(JSON.stringify(out, null, 2));
