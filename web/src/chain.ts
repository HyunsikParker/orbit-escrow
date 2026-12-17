import {
  Account,
  BASE_FEE,
  Contract,
  TransactionBuilder,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import { net } from "./config/testnet";
export const server = new rpc.Server(net.rpc_url, { timeout: 18000 });
server.httpClient.defaults.timeout = 18000;
const contract = new Contract(net.contract_id);
export const u32 = (n: number) => nativeToScVal(n, { type: "u32" });
export const ref = (id: bigint, i: number) => [
  nativeToScVal(id, { type: "u64" }),
  u32(i),
];
export function build(source: Account, method: string, args: xdr.ScVal[]) {
  return new TransactionBuilder(source, {
    fee: BASE_FEE,
    networkPassphrase: net.network,
  })
    .addOperation(contract.call(method, ...args))
    .setTimeout(120)
    .build();
}
async function read<T>(method: string, ...args: xdr.ScVal[]) {
  const sim = await server.simulateTransaction(
    build(new Account(net.actors.client, "0"), method, args),
  );
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error.split("\n")[0]);
  if (!sim.result || rpc.Api.isSimulationRestore(sim))
    throw new Error("Contract data unavailable or archived.");
  return {
    data: scValToNative(sim.result.retval) as T,
    ledger: sim.latestLedger,
  };
}
interface Stats {
  total_escrows: bigint;
  total_locked: bigint;
  total_released: bigint;
  total_refunded: bigint;
}
export interface Escrow {
  escrow_id: bigint;
  client: string;
  agent: string;
  arbiter: string;
  verifier_pubkey: Uint8Array;
  token: string;
  total_budget: bigint;
  per_milestone_cap: bigint;
  milestone_count: number;
  dispute_window_ledgers: number;
  created_ledger: number;
  deadline_ledger: number;
  locked_in_milestones: bigint;
  released_amount: bigint;
  refunded_amount: bigint;
  settled_milestones: number;
  status: number;
}
interface Milestone {
  escrow_id: bigint;
  milestone_idx: number;
  amount: bigint;
  artifact_sha256: Uint8Array;
  metadata_hash: Uint8Array;
  submitted_ledger: number;
  challenge_until: number;
  reason_hash: Uint8Array;
  agent_payout: bigint;
  client_refund: bigint;
  status: number;
}
export async function inspect() {
  const [a, b] = await Promise.all([
    read<Stats>("get_protocol_stats"),
    read<Escrow[]>("list_recent_escrows", u32(20)),
  ]);
  return {
    stats: a.data,
    escrows: b.data,
    ledger: Math.max(a.ledger, b.ledger),
  };
}
export async function milestone(id: bigint, i: number) {
  try {
    return (await read<Milestone>("get_milestone", ...ref(id, i))).data;
  } catch (e) {
    if (e instanceof Error && /Contract, #2\)/.test(e.message)) return null;
    throw e;
  }
}
export function xlm(n: bigint) {
  return (
    (n / 10000000n).toString() +
    ("." + String(n % 10000000n).padStart(7, "0"))
      .replace(/0+$/, "")
      .replace(/\.$/, "")
  );
}
export const hex = (b: Uint8Array) =>
  Array.from(b, (v) => v.toString(16).padStart(2, "0")).join("");
