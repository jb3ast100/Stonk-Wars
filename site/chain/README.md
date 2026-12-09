# Site chain client

`src/chain.js` is the website's Solana Devnet client for the `stonk_wars` program. It builds every instruction by hand from the IDL (`stonk_wars.idl.json`, from the `contracts-ci` branch), so the page only needs `@solana/web3.js`. It is bundled to `/chain.js` and exposed as `window.StonkChain`:

- reads: `config()`, `listings()`, `myCards(owner, knownAssets)`, `myPacks(owner)`, `stonkBalance(owner)`, `solBalance(owner)`, `readMatch(id)`, `openMatches()`
- mint: `buy(wallet, 'starter'|'booster'|'box', qty)` then `open(wallet, packs)` (waits for the ORAO VRF, reveals, claims 5 cards per transaction)
- exchange: `list(wallet, asset, price)`, `cancel(wallet, asset)`, `buyListing(wallet, listing)`
- PvP escrow: `createMatch(wallet, invited?)`, `joinMatch(wallet, id)`, `cancelMatch(wallet, id)`, `claimTimeout(wallet, id)`

`wallet` is `{ address, wallet, account }` for a Wallet Standard wallet or `{ address, legacy }` for an injected provider. Transactions are signed with `solana:signTransaction` (several per approval) and sent to the devnet RPC by the client, so the wallet's own network setting doesn't matter.

```
cd site/chain && npm install
npm run build      # writes /chain.js
npm test           # checks every instruction against Anchor's encoder for the IDL
```

`catalog.json` is a copy of `contracts/catalog.json`; `tools/build_site.py` uses it to map on-chain card ids to the game's cards.
