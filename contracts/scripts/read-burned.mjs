#!/usr/bin/env node
// Reads the dApp's total STONK burned straight from the config account, with no Anchor or web3 library.
// The same ~15 lines work in the browser for the homepage counter (see README).
import { readDeployment } from "./common.mjs";

const dep = readDeployment();
const rpc = process.env.RPC_URL || dep.rpc;
const res = await fetch(rpc, {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getAccountInfo", params: [dep.config, { encoding: "base64" }] }),
});
const data = Buffer.from((await res.json()).result.value.data[0], "base64");
const u64 = (o) => data.readBigUInt64LE(o);
const D = 10 ** dep.stonk_decimals;
const show = (o) => (Number(u64(o)) / D).toLocaleString("en-US");
console.log({
  total_burned: show(221),
  burned_from_mints: show(229),
  burned_from_trades: show(237),
  burned_from_matches: show(245),
  total_to_treasury: show(253),
});
