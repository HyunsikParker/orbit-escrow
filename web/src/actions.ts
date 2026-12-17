import {
  TransactionBuilder,
  Keypair,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import { Buffer } from "buffer";
import { server, build, ref, u32 } from "./chain";
import { net } from "./config/testnet";
export const roles = ["Client", "Agent", "Arbiter"] as const;
export const generate = () => ({
  Client: Keypair.random(),
  Agent: Keypair.random(),
  Arbiter: Keypair.random(),
  Verifier: Keypair.random(),
});
export type Actors = ReturnType<typeof generate>;
export const encode = (s: string) => new TextEncoder().encode(s);
export const digest = async (data: BufferSource) =>
  Buffer.from(await crypto.subtle.digest("SHA-256", data));
export function stroops(s: string) {
  if (!/^\d{1,12}(\.\d{1,7})?$/.test(s))
    throw Error("Enter XLM with up to seven decimal places.");
  const [whole, part = ""] = s.split(".");
  const n = BigInt(whole + part.padEnd(7, "0"));
  if (!n || n > 9223372036854775807n)
    throw Error("Enter a positive amount within the native XLM limit.");
  return n;
}
export function payload(
  id: bigint,
  i: number,
  amount: bigint,
  hash: Uint8Array,
) {
  if (hash.length !== 32 || amount <= 0n || amount >= 1n << 127n)
    throw Error("Invalid attestation input.");
  const bytes = Buffer.alloc(75);
  bytes.write("ORBIT_ESCROW_V1");
  const view = new DataView(bytes.buffer, bytes.byteOffset, 75);
  view.setBigUint64(15, id);
  view.setUint32(23, i);
  view.setBigUint64(27, amount >> 64n);
  view.setBigUint64(35, amount);
  bytes.set(hash, 43);
  return bytes;
}
const pause = () => new Promise((resolve) => setTimeout(resolve, 1500));
export async function balance(k: Keypair) {
  const r = await fetch(net.horizon_url + "/accounts/" + k.publicKey(), {
    signal: AbortSignal.timeout(12000),
  });
  if (r.status === 404) return null;
  if (!r.ok) throw Error("Horizon returned " + r.status);
  const native = (await r.json()).balances.find(
    (b: { asset_type: string }) => b.asset_type === "native",
  );
  if (!native) throw Error("Missing native balance.");
  return String(native.balance);
}
export async function fund(
  k: Keypair,
  onHash: (hash: string) => void,
  retry: boolean,
) {
  if (retry && (await balance(k)) !== null) return;
  const r = await fetch(net.friendbot + "?addr=" + k.publicKey(), {
    signal: AbortSignal.timeout(45000),
  });
  if (!r.ok)
    throw Error("Friendbot returned " + r.status + ". Retry to check funding.");
  const data = await r.json();
  const hash =
    data.hash ??
    (data.envelope_xdr
      ? TransactionBuilder.fromXDR(data.envelope_xdr, net.network)
          .hash()
          .toString("hex")
      : null);
  if (hash) onHash(hash);
  for (let i = 0; i < 8; i++) {
    if ((await balance(k)) !== null) return;
    await pause();
  }
  throw Error("Funding not yet visible. Retry to check Horizon.");
}
const addr = (s: string) => nativeToScVal(s, { type: "address" });
const money = (n: bigint) => nativeToScVal(n, { type: "i128" });
const bytes = (b: Uint8Array) => nativeToScVal(b, { type: "bytes" });
export function createArgs(
  a: Actors,
  total: bigint,
  cap: bigint,
  count: number,
  window: number,
  deadline: number,
) {
  if (
    !Number.isInteger(count) ||
    count < 1 ||
    count > 20 ||
    total < BigInt(count)
  )
    throw Error("Use 1–20 milestones with at least one stroop each.");
  if (cap > total || cap * BigInt(count) < total)
    throw Error(
      "The cap cannot exceed the budget. Combined caps must cover it.",
    );
  if (!Number.isInteger(window) || window < 0 || window > 4294967295 - deadline)
    throw Error("Choose a valid dispute window in whole ledgers.");
  return [
    addr(a.Client.publicKey()),
    addr(a.Agent.publicKey()),
    addr(a.Arbiter.publicKey()),
    bytes(a.Verifier.rawPublicKey()),
    addr(net.native_xlm_sac),
    money(total),
    money(cap),
    u32(count),
    u32(window),
    u32(deadline),
  ];
}
export interface Job {
  id: bigint;
  i: number;
  count: number;
  remaining: bigint;
  cap: bigint;
  work?: { amount: bigint; hash: Uint8Array; disputed?: boolean };
}
export async function submitArgs(j: Job, amount: bigint, hash: Uint8Array) {
  if (amount > j.cap || amount > j.remaining - BigInt(j.count - j.i - 1))
    throw Error(
      "Stay within the cap and leave at least one stroop for each later milestone.",
    );
  const metadata = await digest(
    encode(
      JSON.stringify({
        escrow: String(j.id),
        index: j.i,
        stroops: String(amount),
      }),
    ),
  );
  return [...ref(j.id, j.i), money(amount), bytes(hash), bytes(metadata)];
}
export const splitArgs = (j: Job) => [
  ...ref(j.id, j.i),
  money((j.work!.amount * 3n) / 5n),
];
export const disputeArgs = async (j: Job) => [
  ...ref(j.id, j.i),
  bytes(await digest(encode("Testnet client requests arbitration"))),
];
export const attestArgs = (j: Job, a: Actors) => [
  ...ref(j.id, j.i),
  bytes(a.Verifier.sign(payload(j.id, j.i, j.work!.amount, j.work!.hash))),
];
export type Entry = { method: string; hash: string; status: string };
export type Pending = {
  method: string;
  hash: string;
  done: (value: unknown) => void;
};
export async function send(
  k: Keypair,
  method: string,
  args: xdr.ScVal[],
  done: Pending["done"],
  track: (p: Pending) => void,
) {
  const source = await server.getAccount(k.publicKey());
  const tx = await server.prepareTransaction(build(source, method, args));
  tx.sign(k);
  const p = { method, hash: tx.hash().toString("hex"), done };
  track(p);
  const result = await server.sendTransaction(tx);
  if (result.status === "ERROR" || result.status === "TRY_AGAIN_LATER")
    throw new Rejected("RPC rejected " + method + ": " + result.status);
  return p;
}
export class Rejected extends Error {}
export async function confirm(p: Pending) {
  for (let i = 0; i < 30; i++) {
    const r = await server.getTransaction(p.hash);
    if (r.status === "FAILED")
      throw new Rejected(p.method + " failed on Testnet.");
    if (r.status === "SUCCESS") {
      const value = r.returnValue ? scValToNative(r.returnValue) : undefined;
      if (p.method === "create_escrow" && typeof value !== "bigint")
        throw Error("Escrow ID not available.");
      p.done(value);
      return;
    }
    await pause();
  }
  throw Error("Confirmation is still pending.");
}
