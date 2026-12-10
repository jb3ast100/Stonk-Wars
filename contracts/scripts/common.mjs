// Shared helpers for the devnet scripts.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import anchor from "@anchor-lang/core";
import { Connection, Keypair, PublicKey } from "@solana/web3.js";

export const { BN } = anchor;
export const here = path.dirname(fileURLToPath(import.meta.url));
export const contractsDir = path.resolve(here, "..");
export const DEPLOYMENT_FILE = path.join(contractsDir, "deployments/devnet.json");
// RPC: RPC_URL env var, else the first line of contracts/.rpc-url (gitignored, private), else public devnet.
const rpcFile = path.join(path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), ".rpc-url");
export const RPC =
  process.env.RPC_URL ||
  (fs.existsSync(rpcFile) && fs.readFileSync(rpcFile, "utf8").split(/\r?\n/)[0].trim()) ||
  "https://api.devnet.solana.com";
export const CORE_PROGRAM_ID = new PublicKey("CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d");

export function loadKeypair(p = process.env.KEYPAIR || path.join(os.homedir(), ".config/solana/id.json")) {
  return Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(p, "utf8"))));
}

export function loadIdl() {
  const p = process.env.IDL || path.join(contractsDir, "target/idl/stonk_wars.json");
  return JSON.parse(fs.readFileSync(p, "utf8"));
}

export function setup(wallet = loadKeypair()) {
  const connection = new Connection(RPC, "confirmed");
  const provider = new anchor.AnchorProvider(connection, new anchor.Wallet(wallet), { commitment: "confirmed" });
  const program = new anchor.Program(loadIdl(), provider);
  return { connection, provider, program, wallet };
}

export const pda = (programId, ...seeds) => PublicKey.findProgramAddressSync(seeds, programId)[0];
export const u64le = (n) => new BN(n).toArrayLike(Buffer, "le", 8);
export const u16le = (n) => new BN(n).toArrayLike(Buffer, "le", 2);

export function addresses(programId) {
  return {
    config: pda(programId, Buffer.from("config")),
    catalog: pda(programId, Buffer.from("catalog")),
    player: (owner) => pda(programId, Buffer.from("player"), owner.toBuffer()),
    name: (username) => pda(programId, Buffer.from("name"), Buffer.from(username.toLowerCase())),
    pack: (owner, nonce) => pda(programId, Buffer.from("pack"), owner.toBuffer(), u64le(nonce)),
    listing: (seller, nonce) => pda(programId, Buffer.from("listing"), seller.toBuffer(), u64le(nonce)),
    match: (id) => pda(programId, Buffer.from("match"), u64le(id)),
    vault: (game) => pda(programId, Buffer.from("vault"), game.toBuffer()),
    prizes: pda(programId, Buffer.from("prizes")),
  };
}

export function readDeployment() {
  return fs.existsSync(DEPLOYMENT_FILE) ? JSON.parse(fs.readFileSync(DEPLOYMENT_FILE, "utf8")) : {};
}

export function writeDeployment(d) {
  fs.mkdirSync(path.dirname(DEPLOYMENT_FILE), { recursive: true });
  fs.writeFileSync(DEPLOYMENT_FILE, JSON.stringify(d, null, 2) + "\n");
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
