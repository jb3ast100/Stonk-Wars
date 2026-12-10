# Stonk Wars multiplayer server

Pairs players, runs every multiplayer match itself, and reports the result on Solana devnet.

**Why a server:** cheating can't be an option, so the browsers never decide anything. A player's page only sends
intents ("play card 3 on $TSLA", "short sell", "end turn"). The server checks each one against the real rules
(it loads them from `play/index.html`, so the game and the server can't drift apart), applies it, and sends each
player their own view: their hand, but only the size of the opponent's hand and deck. When the match ends, the
server signs `settle_match` with the program's settle authority key. No other key can report a result.

## Flow

1. **Log in:** the page connects to `/mp` (WebSocket) and the player signs a free login message with their wallet.
2. **Deck:** built only from cards the wallet owns on-chain. The server re-reads the Player account and refuses any
   deck that uses cards the wallet doesn't hold, breaks the deck rules (5 Tickers under the cap, 18 Events,
   6 Whales, 6 Orders), or a wallet with less than 25 STONK.
3. **Queue and pairing:** first in, first out.
4. **Entry fees, on-chain:** player A signs `create_match` (25 STONK into an escrow only player B can join), then B
   signs `join_match` (25 STONK). The server only starts once it sees both payments on-chain. If A doesn't pay in
   2 minutes, B goes back to the front of the queue. If B doesn't pay, A refunds with `cancel_match` (the lobby
   shows a Refund button).
5. **Match:** 15 rounds, 60-second turns, 15-second Flash window before each roll. A player who disconnects has
   90 seconds to come back or forfeits.
6. **Settlement:** win = `settle_match(0|1)`: the winner is credited 45 STONK in the prize pool and the treasury
   gets 5. Draw = both refunded. The winner presses **Claim winnings** in the game (`claim_winnings`, a real
   devnet transaction). Settlements are retried until they land (`$MP_DATA/unsettled.json`).

If the server restarts mid-match, the unfinished matches are settled as draws (both refunded). If the server is
down for more than 2 hours, either player can also refund with `claim_timeout`.

## Run

```
cd server && npm ci
SERVER_KEYPAIR=/etc/stonk-wars/settle-authority.json RPC_URL=https://api.devnet.solana.com node index.js
npm test        # offline: two bots play a full match over the WebSocket API against a mock chain
```

## VPS install (Debian, next to the site in /var/www/stonk-wars)

```
useradd --system --no-create-home stonkmp
mkdir -p /etc/stonk-wars /var/lib/stonk-wars-mp && chown stonkmp: /var/lib/stonk-wars-mp
cd /var/www/stonk-wars/server && npm ci --omit=dev
node deploy/keygen.mjs /etc/stonk-wars/settle-authority.json   # prints the public key
chown stonkmp: /etc/stonk-wars/settle-authority.json
cp deploy/mp.env.example /etc/stonk-wars/mp.env                 # set RPC_URL
cp deploy/stonk-wars-mp.service /etc/systemd/system/ && systemctl enable --now stonk-wars-mp
# nginx: add deploy/nginx-mp.conf to the site's server blocks, then nginx -t && systemctl reload nginx
```

Then make that public key the program's settle authority (admin only, from the contracts folder):
`SETTLE_AUTHORITY=<pubkey> KEYPAIR=<admin keypair> node scripts/setup-devnet.mjs`. It also sends the key 0.5
devnet SOL for fees.
