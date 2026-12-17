import assert from "node:assert/strict";
import { inspect, milestone, xlm } from "./src/chain";
import { net } from "./src/config/testnet";
const { stats, escrows, ledger } = await inspect();
console.log(
  net.contract_id,
  ledger,
  stats,
  escrows.map((e) => [e.escrow_id, e.status, xlm(e.total_budget)]),
);
assert(stats.total_escrows >= 4n && escrows.length >= 4 && ledger > 0);
for (const n of Object.values(stats)) assert.equal(typeof n, "bigint");
const m = await milestone(4n, 0);
assert(m && m.artifact_sha256.length === 32 && m.metadata_hash.length === 32);
console.log("Escrow 4, m0:", m.status, xlm(m.amount), "XLM");
