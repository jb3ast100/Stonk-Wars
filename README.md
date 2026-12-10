# Stonk Wars

A 1v1 market card battler that runs in the browser, plus its website and a preview NFT exchange.

| Path | What it is |
|---|---|
| `index.html` | The website: home, card gallery, NFT exchange (preview), my collection, how to play. **Generated, do not edit by hand.** |
| `play/index.html` | The game itself. Open it in a browser to play. |
| `site/template.html` | Source for the website. |
| `tools/build_site.py` | Builds `index.html` from the template, copying the card data out of `play/index.html`. |
| `server/` | Multiplayer server: matchmaking, server-run matches, and on-chain settlement of the 25 STONK entry fees. See `server/README.md`. |

After changing the game's cards or the site template, rebuild the site:

```
python3 tools/build_site.py
```

The exchange is a front-end preview only: the wallet, balances, listings and prices are simulated and saved in the visitor's browser. There is no blockchain or smart contract yet.

The live site auto-updates from the `main` branch.
