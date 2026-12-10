# Stonk Wars contracts (Solana)

One Anchor program, `stonk_wars`, that runs the STONK economy:

| Feature | What it does |
|---|---|
| **Minting** | Starter Deck = 35 fixed cards for 100 STONK. Booster = 6 cards for 20 STONK. Booster Box = 24 boosters for 432 STONK. **50% of every payment is burned, 50% goes to the treasury.** |
| **Booster odds** | Slots 1–4 Common, slot 5 Uncommon, slot 6 wild: Uncommon 54%, Rare 37%, Epic 5%, Legendary 4%. Randomness comes from the hash of the block the purchase lands in (free, no oracle). |
| **Accounts** | `create_player(username)` makes one Player account per wallet (about 0.0056 SOL rent, once). It holds the username (unique, case-insensitive), the ranked W-L-D record and the card inventory. |
| **Cards** | An on-chain inventory: copies owned of each card id, inside the Player account. Opening packs costs only network fees, with no per-card rent. |
| **Exchange** | List any number of copies of a card at a STONK price each. The copies leave the inventory until sold or cancelled. **10% fee comes out of the price: 5% burned, 5% to the treasury, seller gets 90%.** |
| **Live PvP escrow** | Each player stakes 25 STONK. The game server runs the match and reports the result; the winner is **credited** 45 STONK and pulls it from the prize pool with `claim_winnings`. The house take of 5 goes **all to the treasury**. A draw refunds both. If the server never reports, either player can refund both after 2 hours. |
| **Burn counter** | `Config.total_burned` is the running total burned through the dApp, plus a split by source (mints, trades, matches). |

Every number above is a setting in the `Config` account (`update_config`), not hard-coded.

## Layout

```
programs/stonk_wars/src/
  lib.rs                 instruction list
  state.rs               accounts (Config, Catalog, Pack, Listing, Match)
  fees.rs                fee splits (unit tested)
  rng.rs                 booster slot layout and odds (unit tested)
  instructions/          admin, packs, exchange, matches
programs/stonk_wars/tests/integration.rs   end-to-end tests in LiteSVM
scripts/
  build-catalog.mjs      card list (+ metadata for a future NFT export) from play/index.html
  setup-devnet.mjs       test STONK mint, treasury, config, catalog, collection
  smoke-devnet.mjs       real devnet run: accounts, starter, booster (VRF), trade, ranked match
  read-burned.mjs        reads the burn counter with plain JSON-RPC
catalog.json             card ids, names, rarities, starter deck
metadata/                per-card NFT JSON and placeholder art
deployments/devnet.json  live devnet addresses
```

## Flows

**Create an account:** `create_player(username)`, 3-20 characters of letters, numbers and underscore. Needed before buying, trading or playing ranked.

**Buy a starter deck:** `buy_starter()` takes 100 STONK and adds the 35 starter cards (`Catalog.starter`) to the inventory in the same transaction.

**Buy a booster or box:** `buy_packs(is_box)` takes the STONK and records a pending pack on the Player account (16 bytes after the Player struct, at byte 513: kind u8 (0 none, 1 booster, 2 box), count u8, target slot u64 LE). The target is the slot the purchase lands in, whose hash nobody knows when they sign. In a later transaction (at least one slot later, so ~0.4 s), `reveal()` reads that slot's hash from the SlotHashes sysvar, draws the cards and adds them to the inventory. The `Revealed { pack, owner, cards }` event lists the cards in slot order (or diff the Player inventory). Anyone can call `reveal`, and the result is fixed by the block hash. One pending pack per player: buy again after revealing.

Accounts: `buy_packs` = buyer, config, player, stonk_mint, buyer_token, treasury, token_program, system_program. `reveal` = player, config, catalog, slot_hashes (`SysvarS1otHashes111111111111111111111111111`).

SlotHashes only keeps the last 512 slots (about 3 minutes). If `reveal` comes later than that, it re-targets the current slot, emits `RevealRetargeted`, and opens nothing; call it again a moment later. Because a player who skips the site could peek at a result and wait 3 minutes to re-roll, the site (or the game server) should call `reveal` right after every purchase. Older accounts grow by 16 bytes on their first purchase (the buyer pays ~0.0001 SOL of rent once). `close_pack()` is only for Pack accounts left over from the old ORAO version.

**Exchange:** `list_cards(nonce, card_id, quantity, price_each)`, `cancel_listing()`, `buy_listing(quantity, expected_price_each)`. Find all listings with `getProgramAccounts` filtered on the Listing discriminator.

**Ranked match:** both players need accounts. Player A `create_match(match_id, invited)` (invited = default key for an open match), player B `join_match()`, the game server `settle_match(result)` with 0 = A won, 1 = B won, 2 = draw; this updates both players' W-L-D, staked and won totals. A win moves the payout into the prize pool (PDA `["prizes"]`, a STONK token account owned by the Config PDA) and adds it to the winner's unclaimed winnings (u64 LE at byte 529 of the Player account, 0 if the account is shorter). The winner calls `claim_winnings()` to receive everything unclaimed. Only the settle authority can report results; players cannot. Before anyone joins, A can `cancel_match()`. After the timeout, either player can `claim_timeout()`, which refunds both and counts a no-contest.

The multiplayer game server (`server/` on `main`) is the settle authority: it pairs players, runs every match itself and settles it, so a modified game client cannot change a result.

## PDAs

| Account | Seeds |
|---|---|
| Config | `["config"]` |
| Catalog | `["catalog"]` |
| Player | `["player", wallet]` |
| Username reservation | `["name", lowercase username]` |
| Pack (boosters/boxes) | `["pack", buyer, nonce u64 LE]` |
| Listing | `["listing", seller, nonce u64 LE]` |
| Match | `["match", match_id u64 LE]` |
| Match vault | `["vault", match]` |
| Prize pool | `["prizes"]` |

## Player account layout

Byte offsets (discriminator included; a unit test pins them): owner 8, created_at 40 (i64), wins 48, losses 52, draws 56, no_contests 60 (u32), stonk_staked 64, stonk_won 72 (u64), packs_opened 80, cards_owned 84 (u32), cards 88 (200 x u16: copies of card id 0..199), username length 489 (u32), username 493.

## Homepage burn counter

No library needed. `total_burned` is a little-endian u64 at byte 221 of the config account (a unit test pins this offset):

```js
const res = await fetch("https://api.devnet.solana.com", {
  method: "POST", headers: { "content-type": "application/json" },
  body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getAccountInfo",
    params: [CONFIG_ADDRESS, { encoding: "base64" }] }) });
const b64 = (await res.json()).result.value.data[0];
const bytes = Uint8Array.from(atob(b64), c => c.charCodeAt(0));
const burned = new DataView(bytes.buffer).getBigUint64(221, true);   // raw units
const stonkBurned = Number(burned) / 1e6;                             // test STONK has 6 decimals
```

Bytes 229, 237 and 245 hold the burn from mints, trades and matches; 253 holds the total sent to the treasury.

## Build and test

CI does this on every push to the `contracts` branch and pushes the logs, IDL and addresses to the `contracts-ci` branch (`.github/workflows/contracts.yml`). Locally, with Solana CLI and Anchor 1.2.2:

```
cd contracts
cargo test -p stonk_wars --lib                      # unit tests, no Solana toolchain needed
anchor build -- --features test-rng                 # test build
REQUIRE_SBF=1 cargo test -p stonk_wars --features test-rng
anchor build                                        # deployable build
```

`test-rng` lets the admin supply pack randomness so tests can fix the cards. A deployable build must never use it; CI checks that the release binary differs from the test one, and `reveal_test` always fails in a normal build.

## Devnet

Deploying needs the deployer and program keypairs. In CI they come from the `DEVNET_DEPLOYER_KEYPAIR` and `STONK_WARS_PROGRAM_KEYPAIR` repository secrets, and a commit message containing `[deploy-devnet]` triggers deploy, setup and the smoke test. Keypairs are never committed.

Devnet uses a **test STONK mint** (6 decimals) that the admin can mint freely. For mainnet, initialize with the real STONK mint and a real treasury account instead; nothing in the program is devnet-specific. The settle authority on devnet is the admin wallet; give the game server its own key with `update_config` before real matches.

## Before mainnet

- Optional: let players export a card from the inventory as an NFT (they pay that card's rent).
- A separate game-server key for `settle_authority`, and a multisig for `admin` and the program upgrade authority.
- A security audit.
