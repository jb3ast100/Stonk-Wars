// Makes the game server's settle-authority keypair (devnet). Prints only the public key.
//   node deploy/keygen.mjs /etc/stonk-wars/settle-authority.json
import fs from "node:fs";
import { Keypair } from "@solana/web3.js";
const out = process.argv[2];
if (!out) throw new Error("usage: node deploy/keygen.mjs <path>");
if (!fs.existsSync(out)) fs.writeFileSync(out, JSON.stringify([...Keypair.generate().secretKey]), { mode: 0o600 });
console.log(Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(out, "utf8")))).publicKey.toBase58());
