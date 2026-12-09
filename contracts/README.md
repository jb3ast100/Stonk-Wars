# Stonk Wars contracts (Solana)

One Anchor program, `stonk_wars`, that runs the STONK economy:

| Feature | What it does |
|---|---|
| **Minting** | Starter Deck = 35 fixed cards for 100 STONK. Booster = 6 cards for 20 STONK. Booster Box = 24 boosters for 432 STONK. **50% of every payment is burned, 50% goes to the treasury.** |
| **Booster odds** | Slots 1–4 Common, slot 5 Uncommon, slot 6 wild: Uncommon 54%, Rare 37%, Epic 5%, Legendary 4%. Randomness comes from the [ORAO VRF](https://github.com/orao-network/solana-vrf). |
| **Cards** | Metaplex Core NFTs in one collection whose update authority is the program. Each card carries `card_id` and `rarity` attributes, and its URI is `base_uri + card_id + ".json"`. |
| **Exchange** | List a card for any STONK price. The card is held by the listing until sold or cancelled. **10% fee comes out of the price: 5% burned, 5% to the treasury, seller gets 90%.** |
| **Live PvP escrow** | Each player stakes 25 STONK. The game server reports the result; the winner gets 45, the house take of 5 goes **all to the treasury**. A draw refunds both. If the server never reports, either player can refund both after 2 hours. |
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
  build-catalog.mjs      card list + NFT metadata from play/index.html
  setup-devnet.mjs       test STONK mint, treasury, config, catalog, collection
  smoke-devnet.mjs       real devnet run: starter, booster (VRF), trade, match
  read-burned.mjs        reads the burn counter with plain JSON-RPC
catalog.json             card ids, names, rarities, starter deck
metadata/                per-card NFT JSON and placeholder art
deployments/devnet.json  live devnet addresses
```

## Flows

**Buy a starter deck:** `buy_starter(nonce)` takes 100 STONK and stores the 35 card ids in a `Pack` account. Then call `claim_cards(count)` a few times (5 cards per transaction works well) to mint them. The pack account closes after the last card and refunds its rent.

**Buy a booster or box:** `buy_packs(nonce, is_box)` takes the STONK and requests randomness from ORAO with the pack's address as the seed. A few seconds later `reveal()` fixes the cards (anyone can call it; the VRF decides the result). Then `claim_cards` as above.

**Exchange:** `list_card(price)`, `cancel_listing()`, `buy_listing(expected_price)`. Listings are PDAs `["listing", asset]`, so the site can find them with `getProgramAccounts` filtered on the Listing discriminator.

**Live match:** player A `create_match(match_id, invited)` (invited = default key for an open match), player B `join_match()`, the game server `settle_match(result)` with 0 = A won, 1 = B won, 2 = draw. Before anyone joins, A can `cancel_match()`. After the timeout, either player can `claim_timeout()`.

## PDAs

| Account | Seeds |
|---|---|
| Config | `["config"]` |
| Catalog | `["catalog"]` |
| Pack | `["pack", buyer, nonce u64 LE]` |
| Card NFT | `["card", pack, index u16 LE]` |
| Listing | `["listing", asset]` |
| Match | `["match", match_id u64 LE]` |
| Match vault | `["vault", match]` |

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
solana program dump -u m CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d programs/stonk_wars/tests/fixtures/mpl_core.so
REQUIRE_SBF=1 cargo test -p stonk_wars --features test-rng
anchor build                                        # deployable build (real VRF)
```

`test-rng` lets the admin supply pack randomness so the tests do not need ORAO. A deployable build must never use it; CI checks that the release binary differs from the test one, and `reveal_test` always fails in a normal build.

## Devnet

Deploying needs the deployer and program keypairs. In CI they come from the `DEVNET_DEPLOYER_KEYPAIR` and `STONK_WARS_PROGRAM_KEYPAIR` repository secrets, and a commit message containing `[deploy-devnet]` triggers deploy, setup and the smoke test. Keypairs are never committed.

Devnet uses a **test STONK mint** (6 decimals) that the admin can mint freely. For mainnet, initialize with the real STONK mint and a real treasury account instead; nothing in the program is devnet-specific. The settle authority on devnet is the admin wallet; give the game server its own key with `update_config` before real matches.

## Before mainnet

- Final card art and metadata hosting (currently placeholder SVGs served from this branch).
- A separate game-server key for `settle_authority`, and a multisig for `admin` and the program upgrade authority.
- A security audit.
