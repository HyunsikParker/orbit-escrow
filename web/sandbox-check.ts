import { Account, scValToNative } from "@stellar/stellar-sdk";
import { build, hex, ref, xlm } from "./src/chain";
import {
  generate,
  createArgs,
  submitArgs,
  attestArgs,
  disputeArgs,
  splitArgs,
  encode,
  digest,
  payload,
  stroops,
} from "./src/actions";
function assert(ok: boolean) {
  if (!ok) throw Error("Sandbox check failed");
}
const a = generate();
const hash = await digest(encode("abc"));
assert(
  hex(hash) ===
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
);
const j = {
  id: 0x102030405060708n,
  i: 1,
  count: 2,
  cap: stroops("10"),
  remaining: stroops("7.5"),
  work: { amount: stroops("7.5"), hash },
};
const msg = payload(j.id, j.i, j.work.amount, hash);
assert(
  msg.length === 75 &&
    hex(msg) ===
      "4f524249545f455343524f575f5631010203040506070800000001000000000000000000000000047868c0" +
        hex(hash),
);
const attestation = attestArgs(j, a);
assert(a.Verifier.verify(msg, scValToNative(attestation[2])));
assert(xlm(stroops("1.0000001")) === "1.0000001");
const calls = [
  [
    "create_escrow",
    createArgs(a, stroops("15"), j.cap, 2, 200, 10000000),
    "address address address bytes address i128 i128 u32 u32 u32",
  ],
  [
    "submit_deliverable",
    await submitArgs(j, j.work.amount, hash),
    "u64 u32 i128 bytes bytes",
  ],
  ["approve_and_release", ref(j.id, j.i), "u64 u32"],
  ["release_with_attestation", attestation, "u64 u32 bytes"],
  ["open_dispute", await disputeArgs(j), "u64 u32 bytes"],
  ["resolve_dispute", splitArgs(j), "u64 u32 i128"],
] as const;
for (const [method, args, types] of calls) {
  assert(
    args.map((v) => v.switch().name.slice(3).toLowerCase()).join(" ") === types,
  );
  const tx = build(new Account(a.Client.publicKey(), "0"), method, args);
  tx.sign(a.Client);
  assert(tx.toXDR().length > 0);
}
console.log("PASS: 6 sandbox calls, SHA-256, 75-byte payload and Ed25519");
