// Checks every instruction chain.js builds against Anchor's own encoder for the IDL, and the account decoders.
import fs from "node:fs";
import anchor from "@anchor-lang/core";
import { Keypair, PublicKey, SystemProgram, Connection } from "@solana/web3.js";
globalThis.window = globalThis; globalThis.dispatchEvent = () => {}; globalThis.Event = class {}; globalThis.localStorage = { getItem: () => null };
eval(fs.readFileSync(new URL("../../chain.js", import.meta.url), "utf8"));
const C = window.StonkChain, T = C._test, D = C.D, P = (s) => new PublicKey(s), BN = anchor.BN;
const idl = JSON.parse(fs.readFileSync(new URL("stonk_wars.idl.json", import.meta.url), "utf8"));
const program = new anchor.Program(idl, new anchor.AnchorProvider(new Connection("http://127.0.0.1:1"), new anchor.Wallet(Keypair.generate()), {}));
const me = Keypair.generate().publicKey, other = Keypair.generate().publicKey, vt = Keypair.generate().publicKey;
const TOK = P(D.token), ATA = P(D.ata), SYS = SystemProgram.programId, cfg = P(D.config), MINT = P(D.mint);
const ata = (o) => PublicKey.findProgramAddressSync([o.toBuffer(), TOK.toBuffer(), MINT.toBuffer()], ATA)[0];
let fails = 0;
const cmp = (name, a, b) => {
  const f = (i) => i.keys.map((k) => k.pubkey.toBase58() + (k.isWritable ? "W" : "") + (k.isSigner ? "S" : ""));
  const ok = Buffer.from(a.data).equals(Buffer.from(b.data)) && JSON.stringify(f(a)) === JSON.stringify(f(b)) && a.programId.equals(b.programId);
  console.log(ok ? "OK  " : "FAIL", name); if (!ok) { fails++; console.log(f(a), f(b), Buffer.from(a.data).toString("hex"), Buffer.from(b.data).toString("hex")); }
};
console.log("config pda matches deployment:", T.configPda().toBase58() === D.config);
cmp("create_player", T.ixCreatePlayer(me, "Jon_42"), await program.methods.createPlayer("Jon_42").accountsPartial({ owner: me, player: T.playerPda(me), nameRecord: T.namePda("Jon_42"), systemProgram: SYS }).instruction());
cmp("buy_starter", T.ixBuyStarter(me), await program.methods.buyStarter().accountsPartial({ buyer: me, config: cfg, catalog: P(D.catalog), player: T.playerPda(me), stonkMint: MINT, buyerToken: ata(me), treasury: P(D.treasury), tokenProgram: TOK, systemProgram: SYS }).instruction());
const nonce = 1733770000123456, pack = Keypair.generate().publicKey;
for (const box of [false, true]) cmp("buy_packs box=" + box, T.ixBuyPacks(me, box), await program.methods.buyPacks(box).accountsPartial({ buyer: me, config: cfg, player: T.playerPda(me), stonkMint: MINT, buyerToken: ata(me), treasury: P(D.treasury), tokenProgram: TOK, systemProgram: SYS }).instruction());
cmp("reveal", T.ixReveal(me), await program.methods.reveal().accountsPartial({ player: T.playerPda(me), config: cfg, catalog: P(D.catalog), slotHashes: P("SysvarS1otHashes111111111111111111111111111") }).instruction());
cmp("close_pack", T.ixClosePack(me, pack), await program.methods.closePack().accountsPartial({ owner: me, pack }).instruction());
const L = T.listingPda(me, nonce);
cmp("list_cards", T.ixList(me, nonce, 42, 3, 12500000n), await program.methods.listCards(new BN(nonce), 42, 3, new BN(12500000)).accountsPartial({ seller: me, config: cfg, sellerPlayer: T.playerPda(me), listing: L, systemProgram: SYS }).instruction());
cmp("cancel_listing", T.ixCancel(me, L.toBase58()), await program.methods.cancelListing().accountsPartial({ seller: me, sellerPlayer: T.playerPda(me), listing: L }).instruction());
const l = { listing: T.listingPda(other, 7).toBase58(), seller: other.toBase58(), priceRaw: "7000000" };
cmp("buy_listing", T.ixBuyListing(me, l, 2), await program.methods.buyListing(2, new BN(7000000)).accountsPartial({ buyer: me, config: cfg, buyerPlayer: T.playerPda(me), listing: P(l.listing), seller: other, stonkMint: MINT, buyerToken: ata(me), sellerToken: ata(other), treasury: P(D.treasury), tokenProgram: TOK, associatedTokenProgram: ATA, systemProgram: SYS }).instruction());
// matches: capture what the flows build
const captured = []; const fakeWallet = { address: me.toBase58(), legacy: { signTransaction: async (t) => { captured.push(...t.instructions); throw new Error("stop"); } } };
globalThis.fetch = async () => ({ status: 200, headers: { get: () => null }, json: async () => ({ result: { value: { blockhash: "11111111111111111111111111111111" } } }) });
const take = async (f) => { captured.length = 0; try { await f(); } catch (e) {} return captured.filter((i) => i.programId.toBase58() === D.program)[0]; };
const mid = 1733770000999000, game = T.matchPda(mid), vault = T.vaultPda(game);
cmp("create_match", await take(() => C.createMatch(fakeWallet, null, mid)), await program.methods.createMatch(new BN(mid), PublicKey.default).accountsPartial({ playerA: me, config: cfg, playerAAccount: T.playerPda(me), game, vault, stonkMint: MINT, playerAToken: ata(me), tokenProgram: TOK, systemProgram: SYS }).instruction());
cmp("join_match", await take(() => C.joinMatch(fakeWallet, mid)), await program.methods.joinMatch().accountsPartial({ playerB: me, playerBAccount: T.playerPda(me), config: cfg, game, vault, stonkMint: MINT, playerBToken: ata(me), tokenProgram: TOK }).instruction());
cmp("cancel_match", await take(() => C.cancelMatch(fakeWallet, mid)), await program.methods.cancelMatch().accountsPartial({ playerA: me, config: cfg, game, vault, stonkMint: MINT, playerAToken: ata(me), tokenProgram: TOK }).instruction());
cmp("claim_winnings", T.ixClaimWinnings(me), await program.methods.claimWinnings().accountsPartial({ owner: me, config: cfg, player: T.playerPda(me), prizes: T.prizesPda(), stonkMint: MINT, ownerToken: ata(me), tokenProgram: TOK }).instruction());
const coder = program.coder.accounts;
const cards = Array(200).fill(0); cards[3] = 2; cards[99] = 7;
const pb = await coder.encode("player", { owner: me, createdAt: new BN(11), wins: 5, losses: 3, draws: 1, noContests: 2, stonkStaked: new BN(25e6), stonkWon: new BN(45e6), packsOpened: 4, cardsOwned: 9, cards, bump: 1, username: "Jon_42" });
console.log("player decode", JSON.stringify({ ...T.decodePlayer(pb), cards: undefined }), T.decodePlayer(pb).cards[3], T.decodePlayer(pb).cards[99]);
// pending pack lives after the struct, at byte 513 of the (529-byte) Player account
const full = Buffer.alloc(529); pb.copy(full); full[513] = 2; full[514] = 24; full.writeBigUInt64LE(987654321n, 515);
const pend = T.decodePlayer(full).pending, none = T.decodePlayer(pb).pending;
const pendOk = pend && pend.kind === "box" && pend.count === 24 && pend.targetSlot === 987654321 && none === null;
console.log(pendOk ? "OK  " : "FAIL", "pending decode", JSON.stringify(pend)); if (!pendOk) fails++;
// unclaimed match winnings: u64 at byte 529 of the 545-byte Player account (0 if the account is shorter)
const big = Buffer.alloc(545); pb.copy(big); big.writeBigUInt64LE(45000000n, 529);
const unOk = T.decodePlayer(big).unclaimed === 45 && T.decodePlayer(full).unclaimed === 0 && T.decodePlayer(big).pending === null;
console.log(unOk ? "OK  " : "FAIL", "unclaimed decode", T.decodePlayer(big).unclaimed); if (!unOk) fails++;
// events built by hand (the IDL's type coder doesn't cover them): disc | pack | owner | vec<u16>, and disc | player | u64
const u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; }, u16s = (a) => Buffer.concat(a.map((x) => { const b = Buffer.alloc(2); b.writeUInt16LE(x); return b; }));
const tgt = Buffer.alloc(8); tgt.writeBigUInt64LE(4242n);
const pd = (...parts) => "Program data: " + Buffer.concat(parts).toString("base64");
const logs = ["Program log: Instruction: Reveal", pd(Buffer.from([180, 7, 199, 88, 154, 19, 181, 154]), pack.toBuffer(), me.toBuffer(), u32(6), u16s([3, 4, 5, 6, 60, 99])), pd(Buffer.from([54, 82, 74, 85, 8, 82, 45, 53]), T.playerPda(me).toBuffer(), tgt)];
const E = T.parseEvents(logs), evOk = E.length === 2 && E[0].owner === me.toBase58() && E[0].cards.join() === "3,4,5,6,60,99" && E[1].targetSlot === 4242;
console.log(evOk ? "OK  " : "FAIL", "events", JSON.stringify(E)); if (!evOk) fails++;
const lb = await coder.encode("listing", { seller: me, cardId: 42, quantity: 3, price: new BN(12500000), nonce: new BN(nonce), createdAt: new BN(1700000001), bump: 1 });
console.log("listing decode", JSON.stringify(T.decodeListing("y", lb)));
process.exitCode = fails ? 1 : 0;
