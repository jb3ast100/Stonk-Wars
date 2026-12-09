import fs from "node:fs";
import anchor from "@anchor-lang/core";
import { Keypair, PublicKey, SystemProgram, Connection } from "@solana/web3.js";
globalThis.window = globalThis; globalThis.dispatchEvent = () => {}; globalThis.Event = class {};
eval(fs.readFileSync("../../chain.js", "utf8"));
const C = window.StonkChain, T = C._test;
const idl = JSON.parse(fs.readFileSync("stonk_wars.idl.json", "utf8"));
const provider = new anchor.AnchorProvider(new Connection("http://127.0.0.1:1"), new anchor.Wallet(Keypair.generate()), {});
const program = new anchor.Program(idl, provider);
const BN = anchor.BN, D = C.D, P = (s) => new PublicKey(s);
const me = Keypair.generate().publicKey, seller = Keypair.generate().publicKey, asset = Keypair.generate().publicKey, vt = Keypair.generate().publicKey;
const ATA = P("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"), TOK = P(D.token);
const ata = (o) => PublicKey.findProgramAddressSync([o.toBuffer(), TOK.toBuffer(), P(D.mint).toBuffer()], ATA)[0];
const cmp = (name, a, b) => {
  const ka = a.keys.map((k) => k.pubkey.toBase58() + (k.isWritable ? "W" : "") + (k.isSigner ? "S" : "")), kb = b.keys.map((k) => k.pubkey.toBase58() + (k.isWritable ? "W" : "") + (k.isSigner ? "S" : ""));
  const ok = Buffer.from(a.data).equals(Buffer.from(b.data)) && JSON.stringify(ka) === JSON.stringify(kb) && a.programId.equals(b.programId);
  console.log(ok ? "OK  " : "FAIL", name); if (!ok) { console.log(ka, kb, Buffer.from(a.data).toString("hex"), Buffer.from(b.data).toString("hex")); process.exitCode = 1; }
};
const nonce = 1733770000123456;
const cfg = P(D.config);
console.log("config pda matches deployment:", T.configPda().toBase58() === D.config, "network", T.vrfNetwork().toBase58());
let mine = T.ixBuyStarter(me, nonce).ix;
let ref = await program.methods.buyStarter(new BN(nonce)).accountsPartial({ buyer: me, config: cfg, catalog: P(D.catalog), pack: T.packPda(me, nonce), stonkMint: P(D.mint), buyerToken: ata(me), treasury: P(D.treasury), tokenProgram: TOK, systemProgram: SystemProgram.programId }).instruction();
cmp("buy_starter", mine, ref);
const pack = T.packPda(me, nonce);
for (const box of [false, true]) {
  mine = T.ixBuyPacks(me, nonce, box, vt).ix;
  ref = await program.methods.buyPacks(new BN(nonce), box).accountsPartial({ buyer: me, config: cfg, pack, stonkMint: P(D.mint), buyerToken: ata(me), treasury: P(D.treasury), vrfProgram: P(D.vrf), vrfNetworkState: T.vrfNetwork(), vrfTreasury: vt, vrfRequest: T.vrfRequest(pack), tokenProgram: TOK, systemProgram: SystemProgram.programId }).instruction();
  cmp("buy_packs box=" + box, mine, ref);
}
cmp("reveal", T.ixReveal(pack), await program.methods.reveal().accountsPartial({ pack, catalog: P(D.catalog), vrfRequest: T.vrfRequest(pack) }).instruction());
const cards = [0, 1, 2, 3, 4].map((i) => ({ pubkey: T.cardPda(pack, 5 + i), isSigner: false, isWritable: true }));
cmp("claim_cards", T.ixClaim(me, pack, 5, 5), await program.methods.claimCards(5).accountsPartial({ owner: me, config: cfg, catalog: P(D.catalog), pack, collection: P(D.collection), coreProgram: P(D.core), systemProgram: SystemProgram.programId }).remainingAccounts(cards).instruction());
// exchange: capture the ixs the module builds by stubbing run via a fake wallet that throws after capture
const captured = [];
const fakeWallet = { address: me.toBase58(), legacy: { signTransaction: async (t) => { captured.push(...t.instructions); throw new Error("stop"); } } };
globalThis.fetch = async () => ({ json: async () => ({ result: { value: { blockhash: "11111111111111111111111111111111" } } }) });
const take = async (f) => { captured.length = 0; try { await f(); } catch (e) {} return captured.filter((i) => i.programId.toBase58() === D.program)[0]; };
cmp("list_card", await take(() => C.list(fakeWallet, asset.toBase58(), 12.5)), await program.methods.listCard(new BN(12500000)).accountsPartial({ seller: me, config: cfg, asset, collection: P(D.collection), listing: T.listingPda(asset), coreProgram: P(D.core), systemProgram: SystemProgram.programId }).instruction());
cmp("cancel_listing", await take(() => C.cancel(fakeWallet, asset.toBase58())), await program.methods.cancelListing().accountsPartial({ seller: me, config: cfg, listing: T.listingPda(asset), asset, collection: P(D.collection), coreProgram: P(D.core), systemProgram: SystemProgram.programId }).instruction());
cmp("buy_listing", await take(() => C.buyListing(fakeWallet, { asset: asset.toBase58(), seller: seller.toBase58(), priceRaw: "7000000" })), await program.methods.buyListing(new BN(7000000)).accountsPartial({ buyer: me, config: cfg, listing: T.listingPda(asset), seller, asset, collection: P(D.collection), stonkMint: P(D.mint), buyerToken: ata(me), sellerToken: ata(seller), treasury: P(D.treasury), coreProgram: P(D.core), tokenProgram: TOK, associatedTokenProgram: ATA, systemProgram: SystemProgram.programId }).instruction());
// decoders vs anchor coder
const coder = program.coder.accounts;
const packBuf = await coder.encode("pack", { owner: me, kind: 1, nonce: new BN(nonce), vrfSeed: Array(32).fill(7), revealed: true, packCount: 1, cards: [3, 4, 5, 6, 60, 99], claimed: 2, createdAt: new BN(1700000000), bump: 254 });
console.log("pack decode", JSON.stringify(T.decodePack("x", packBuf)));
const lb = await coder.encode("listing", { seller, asset, price: new BN(12500000), createdAt: new BN(1700000001), bump: 1 });
const L = T.decodeListing("y", lb); console.log("listing decode", L.seller === seller.toBase58(), L.asset === asset.toBase58(), L.price, L.createdAt);
console.log("enc58 disc", T.enc58([218, 32, 50, 73, 43, 134, 26, 58]), anchor.utils.bytes.bs58.encode(Buffer.from([218, 32, 50, 73, 43, 134, 26, 58])), T.enc58([1]), anchor.utils.bytes.bs58.encode(Buffer.from([1])));
const B2 = Keypair.generate().publicKey, mid = 1733770000999000, game = T.matchPda(mid), vault = T.vaultPda(game);
const take2 = async (f, w = fakeWallet) => { captured.length = 0; try { await f(); } catch (e) {} return captured.filter((i) => i.programId.toBase58() === D.program)[0]; };
cmp("create_match open", await take2(() => C.createMatch(fakeWallet, null, mid)), await program.methods.createMatch(new BN(mid), PublicKey.default).accountsPartial({ playerA: me, config: cfg, game, vault, stonkMint: P(D.mint), playerAToken: ata(me), tokenProgram: TOK, systemProgram: SystemProgram.programId }).instruction());
cmp("create_match invite", await take2(() => C.createMatch(fakeWallet, B2.toBase58(), mid)), await program.methods.createMatch(new BN(mid), B2).accountsPartial({ playerA: me, config: cfg, game, vault, stonkMint: P(D.mint), playerAToken: ata(me), tokenProgram: TOK, systemProgram: SystemProgram.programId }).instruction());
cmp("join_match", await take2(() => C.joinMatch(fakeWallet, mid)), await program.methods.joinMatch().accountsPartial({ playerB: me, config: cfg, game, vault, stonkMint: P(D.mint), playerBToken: ata(me), tokenProgram: TOK }).instruction());
cmp("cancel_match", await take2(() => C.cancelMatch(fakeWallet, mid)), await program.methods.cancelMatch().accountsPartial({ playerA: me, config: cfg, game, vault, stonkMint: P(D.mint), playerAToken: ata(me), tokenProgram: TOK }).instruction());
const mb = await coder.encode("match", { matchId: new BN(mid), playerA: me, playerB: B2, invited: PublicKey.default, entry: new BN(25e6), status: 1, createdAt: new BN(5), startedAt: new BN(6), bump: 1, vaultBump: 2 });
console.log("match decode", JSON.stringify(T.decodeMatch("z", mb)));
