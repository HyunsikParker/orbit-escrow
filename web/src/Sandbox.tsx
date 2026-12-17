import { useState, useRef } from "react";
import { CopyID, Tx } from "./common";
import { hex, ref, xlm, server } from "./chain";
import {
  type Actors,
  type Pending,
  type Entry,
  type Job,
  generate,
  roles,
  balance,
  fund,
  stroops,
  digest,
  encode,
  send,
  confirm,
  Rejected,
  createArgs,
  submitArgs,
  attestArgs,
  splitArgs,
  disputeArgs,
} from "./actions";

export function Sandbox({ refresh }: { refresh: () => void }) {
  const [keys, setKeys] = useState<Actors>();
  const [balances, setBalances] = useState<string[]>([]);
  const [busy, setBusy] = useState(""),
    [error, setError] = useState("");
  const [logs, setLogs] = useState<Entry[]>([]);
  const pending = useRef<Pending | null>(null);
  const [job, setJob] = useState<Job>();
  const [text, setText] = useState(""),
    [file, setFile] = useState<File>();
  const [amount, setAmount] = useState("");
  const [preview, setPreview] = useState("");
  const [form, setForm] = useState(["15", "10", "2", "200"]);
  const complete = job && job.i === job.count;
  const work = job?.work;
  const disabled = !!busy || !!pending.current;
  function log(entry: Entry) {
    setLogs((prev) => [...prev.filter((l) => l.hash !== entry.hash), entry]);
  }
  async function update(a: Actors) {
    const values = await Promise.all(roles.map((role) => balance(a[role])));
    setBalances(values.map((v) => v ?? "Unfunded"));
    if (values.includes(null)) throw Error("Some actors still need funding.");
  }
  async function run(title: string, action: () => Promise<void>) {
    setBusy(title);
    setError("");
    try {
      await action();
    } catch (e) {
      if (e instanceof Rejected && pending.current) {
        log({
          method: pending.current.method,
          hash: pending.current.hash,
          status: "Failed",
        });
        pending.current = null;
        refresh();
      }
      setError(
        (e instanceof Error
          ? e.message.split("\n")[0].slice(0, 240)
          : "Request failed.") +
          (pending.current ? " Check the transaction before continuing." : ""),
      );
    } finally {
      setBusy("");
    }
  }
  async function finish(p: Pending) {
    setBusy("Confirming " + p.method);
    await confirm(p);
    pending.current = null;
    log({ method: p.method, hash: p.hash, status: "Confirmed" });
    refresh();
    setBalances([]);
    try {
      await update(keys!);
    } catch {
      setError("Transaction confirmed. Refresh balances to check Horizon.");
    }
  }
  async function invoke(
    role: (typeof roles)[number],
    method: string,
    args: Parameters<typeof send>[2],
    done: Pending["done"],
  ) {
    setBusy("Preparing " + method);
    const p = await send(keys![role], method, args, done, (p) => {
      pending.current = p;
      log({ method: p.method, hash: p.hash, status: "Pending" });
    });
    await finish(p);
  }
  function select(next: Job) {
    setJob(next);
    const share = next.remaining / BigInt(next.count - next.i || 1);
    setAmount(xlm(share > next.cap ? next.cap : share));
    setFile(undefined);
    setText("");
    setPreview("");
  }
  function settled() {
    select({
      ...job!,
      remaining: job!.remaining - work!.amount,
      i: job!.i + 1,
      work: undefined,
    });
  }
  const ready = balances.length === 3 && !balances.includes("Unfunded");
  return (
    <>
      <h1>Interactive Testnet Sandbox</h1>
      <p>
        <strong>Testnet only.</strong> Private keys stay in browser memory. We
        never store or transmit them. Reloading clears your keys and log. Public
        addresses and signed transactions go to Stellar Testnet.
      </p>
      <div className="steps">
        <section>
          <h2>1. Provision ephemeral Testnet actors</h2>
          <p>
            Friendbot funds three accounts. A separate Ed25519 key signs
            attestations locally.
          </p>
          {keys &&
            [...roles, "Verifier" as const].map((role, i) => (
              <div className="line" key={role}>
                <b>{role}</b>
                <CopyID value={keys[role].publicKey()} label={role} />
                <code>
                  {i === 3
                    ? "Signing only"
                    : balances[i] && balances[i] !== "Unfunded"
                      ? balances[i] + " XLM"
                      : (balances[i] ?? "Balance unavailable")}
                </code>
              </div>
            ))}
          <button
            disabled={disabled}
            onClick={() =>
              run("Checking Testnet accounts", async () => {
                const a = keys ?? generate();
                setKeys(a);
                if (!ready)
                  for (const role of roles) {
                    setBusy("Funding " + role);
                    await fund(
                      a[role],
                      (hash) => {
                        log({
                          hash,
                          status: "Funded",
                          method: "Friendbot · " + role,
                        });
                        refresh();
                      },
                      !!keys,
                    );
                  }
                await update(a);
              })
            }
          >
            {ready
              ? "Refresh balances"
              : keys
                ? "Retry funding"
                : "Provision Testnet actors"}
          </button>
        </section>
        <section>
          <h2>2. Create live escrow</h2>
          <fieldset disabled={disabled || !ready || (!!job && !complete)}>
            <div className="fields">
              {[
                "Budget (XLM)",
                "Per-milestone cap (XLM)",
                "Milestones",
                "Dispute window (ledgers)",
              ].map((label, i) => (
                <label key={label}>
                  {label}
                  <input
                    type="number"
                    min={i < 2 ? "0.0000001" : i === 2 ? 1 : 0}
                    step={i < 2 ? "0.0000001" : 1}
                    value={form[i]}
                    onChange={(e) =>
                      setForm(
                        form.map((v, k) => (k === i ? e.target.value : v)),
                      )
                    }
                  />
                </label>
              ))}
            </div>
            <p>Deadline: 17,280 ledgers after the latest ledger at creation.</p>
            <button
              onClick={() =>
                run("Reading latest ledger", async () => {
                  const [budget, c, n, w] = form;
                  if (!w) throw Error("Enter the dispute window.");
                  const remaining = stroops(budget),
                    cap = stroops(c),
                    count = Number(n);
                  const deadline =
                    (await server.getLatestLedger()).sequence + 17280;
                  await invoke(
                    "Client",
                    "create_escrow",
                    createArgs(
                      keys!,
                      remaining,
                      cap,
                      count,
                      Number(w),
                      deadline,
                    ),
                    (id) =>
                      select({ id: id as bigint, i: 0, count, remaining, cap }),
                  );
                })
              }
            >
              Create live escrow
            </button>
          </fieldset>
          {job && (
            <p role="status">
              Escrow #{String(job.id)} ·{" "}
              {complete
                ? "All milestones settled"
                : job.i +
                  " of " +
                  job.count +
                  " settled · " +
                  xlm(job.remaining) +
                  " XLM held"}
            </p>
          )}
        </section>
        <section>
          <h2>3. Hash &amp; submit deliverable</h2>
          <fieldset
            disabled={disabled || !job || complete || !!work}
            key={job?.id + ":" + job?.i}
          >
            <label>
              Deliverable text
              <textarea
                disabled={!!file}
                value={text}
                onChange={(e) => {
                  setText(e.target.value);
                  setPreview("");
                }}
              />
            </label>
            <div className="fields">
              <label>
                Or use a local file
                <input
                  type="file"
                  onChange={(e) => {
                    setFile(e.target.files?.[0]);
                    setPreview("");
                  }}
                />
              </label>
              <label>
                Milestone amount (XLM)
                <input
                  inputMode="decimal"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                />
              </label>
            </div>
            <p>
              Only hashes go on-chain. A selected file takes priority over text.
            </p>
            <button
              disabled={!text && !file}
              onClick={() =>
                run("Hashing locally", async () => {
                  const hash = await digest(
                    file ? await file.arrayBuffer() : encode(text),
                  );
                  setPreview(hex(hash));
                  const n = stroops(amount);
                  await invoke(
                    "Agent",
                    "submit_deliverable",
                    await submitArgs(job!, n, hash),
                    () => setJob({ ...job!, work: { hash, amount: n } }),
                  );
                })
              }
            >
              Hash &amp; submit {job && !complete ? "m" + job.i : ""}
            </button>
          </fieldset>
          {preview && (
            <p>
              SHA-256 <code>{preview}</code>
            </p>
          )}
        </section>
        <section>
          <h2>4. Settle on-chain</h2>
          <p>
            {work
              ? xlm(work.amount) +
                " XLM · " +
                (work.disputed ? "Disputed" : "Submitted")
              : "Submit a milestone to enable settlement."}{" "}
            Arbitration pays 60% to the agent, rounded down to whole stroops,
            and returns the rest to the client.
          </p>
          <fieldset className="actions" disabled={disabled || !work}>
            <button
              disabled={work?.disputed}
              onClick={() =>
                run("Signing", () =>
                  invoke(
                    "Agent",
                    "release_with_attestation",
                    attestArgs(job!, keys!),
                    settled,
                  ),
                )
              }
            >
              Release via Ed25519 Attestation
            </button>
            <button
              disabled={work?.disputed}
              onClick={() =>
                run("Approving", () =>
                  invoke(
                    "Client",
                    "approve_and_release",
                    ref(job!.id, job!.i),
                    settled,
                  ),
                )
              }
            >
              Approve &amp; Release (Client)
            </button>
            <button
              onClick={() =>
                run("Arbitrating", async () => {
                  if (!work!.disputed)
                    await invoke(
                      "Client",
                      "open_dispute",
                      await disputeArgs(job!),
                      () =>
                        setJob({ ...job!, work: { ...work!, disputed: true } }),
                    );
                  await invoke(
                    "Arbiter",
                    "resolve_dispute",
                    splitArgs(job!),
                    settled,
                  );
                })
              }
            >
              {work?.disputed
                ? "Resume arbiter split (60/40)"
                : "Open Dispute & Arbiter Split (60/40)"}
            </button>
          </fieldset>
        </section>
      </div>
      {(busy || error) && (
        <div className="feedback" role="status">
          {busy ? busy + "…" : error}{" "}
          {!busy && pending.current && (
            <button
              onClick={() => run("Checking", () => finish(pending.current!))}
            >
              Check transaction
            </button>
          )}
        </div>
      )}
      <section>
        <h2>Session Transaction Log</h2>
        {!logs.length && <p>No transactions this session.</p>}
        {logs.map((l) => (
          <div className="line" key={l.hash}>
            <code>{l.method}</code>
            {l.status}
            <Tx hash={l.hash} />
          </div>
        ))}
      </section>
    </>
  );
}
