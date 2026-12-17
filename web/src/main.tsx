import { createRoot } from "react-dom/client";
import { useEffect, useState, useCallback, useRef } from "react";
import {
  Activity,
  FlaskConical,
  Workflow,
  ArrowUpRight,
  RefreshCw,
  ChevronDown,
  Layers,
  LockKeyhole,
  ArrowUpRightFromSquare,
  Undo2,
} from "lucide-react";
import { net } from "./config/testnet";
import { CopyID, Status } from "./common";
import { type Escrow, inspect, milestone, hex, xlm } from "./chain";
import { Sandbox } from "./Sandbox";
import { Verification } from "./Verification";
import "./style.css";

const tabs = [
  "Live Inspector",
  "Interactive Testnet Sandbox",
  "Verification & Architecture",
];
const parties = ["Client", "Agent", "Arbiter"] as const;
function Details({ e }: { e: Escrow }) {
  const [rows, set] = useState<Awaited<ReturnType<typeof milestone>>[]>();
  const [error, fail] = useState(""),
    [attempt, retry] = useState(0);
  useEffect(() => {
    let current = true;
    set(undefined);
    fail("");
    async function load() {
      const results = [];
      for (let i = 0; i < e.milestone_count && current; i += 4) {
        results.push(
          ...(await Promise.all(
            Array.from({ length: Math.min(4, e.milestone_count - i) }, (_, j) =>
              milestone(e.escrow_id, i + j),
            ),
          )),
        );
      }
      if (current) set(results);
    }
    load().catch((err) => {
      if (current) fail(String(err));
    });
    return () => {
      current = false;
    };
  }, [e, attempt]);
  return (
    <div className="details">
      <strong>
        Milestones · {xlm(e.locked_in_milestones)} XLM reserved in pending work
      </strong>
      {error ? (
        <p role="alert">
          {error} <button onClick={() => retry(attempt + 1)}>Retry</button>
        </p>
      ) : !rows ? (
        <p role="status">Reading milestones…</p>
      ) : (
        rows.map((m, i) => (
          <div className="milestone" key={i}>
            <b>m{i}</b>
            {!m ? (
              "Not submitted"
            ) : (
              <>
                <Status
                  name={
                    ["Submitted", "Released", "Disputed", "Resolved"][m.status]
                  }
                />
                <code>{xlm(m.amount)} XLM</code>
                <span>
                  Challenge until <code>{m.challenge_until}</code>
                </span>
                <span>
                  Agent payout <code>{xlm(m.agent_payout)} XLM</code>
                </span>
                <span>
                  Client refund <code>{xlm(m.client_refund)} XLM</code>
                </span>
                <code className="hash">
                  artifact_sha256　{hex(m.artifact_sha256)}
                </code>
                <code className="hash">
                  metadata_hash　 {hex(m.metadata_hash)}
                </code>
              </>
            )}
          </div>
        ))
      )}
    </div>
  );
}
const columns = [
  "Escrow",
  "Status",
  "Budget",
  "Released",
  "Refunded",
  "Locked",
  "Cap / milestone",
  "Milestones",
  "Deadline ledger",
];
function Row({ e }: { e: Escrow }) {
  const [open, toggle] = useState(false);
  const locked = e.total_budget - e.released_amount - e.refunded_amount;
  const amounts = [
    e.total_budget,
    e.released_amount,
    e.refunded_amount,
    locked,
    e.per_milestone_cap,
  ];
  return (
    <article className={open ? "expanded" : ""}>
      <button
        className="record grid"
        aria-expanded={open}
        onClick={() => toggle(!open)}
      >
        <strong>#{String(e.escrow_id)}</strong>
        <Status name={["Active", "Completed", "Expired"][e.status]} />
        {amounts.map((n, i) => (
          <code
            key={i}
            data-label={columns[i + 2]}
            title={String(n) + " stroops"}
          >
            {xlm(n)}
          </code>
        ))}
        <span data-label="Settled" className="progress">
          <code>
            {e.settled_milestones}/{e.milestone_count}
          </code>
          <progress value={e.settled_milestones} max={e.milestone_count} />
        </span>
        <code data-label="Deadline ledger">{e.deadline_ledger}</code>
        <ChevronDown />
      </button>
      <div className="parties">
        {parties.map((role, i) => (
          <span key={role}>
            {role}{" "}
            <CopyID label={role} value={[e.client, e.agent, e.arbiter][i]} />
          </span>
        ))}
      </div>
      {open && <Details e={e} key={e.created_ledger} />}
    </article>
  );
}
function App() {
  const [tab, change] = useState(0),
    [data, set] = useState<Awaited<ReturnType<typeof inspect>>>();
  const [error, fail] = useState(""),
    [loading, wait] = useState(true),
    [filter, choose] = useState("All");
  const serial = useRef(0);
  const refresh = useCallback(() => {
    const id = ++serial.current;
    wait(true);
    fail("");
    inspect()
      .then((result) => {
        if (id === serial.current) set(result);
      })
      .catch((e) => {
        if (id === serial.current) {
          set(undefined);
          fail(String(e));
        }
      })
      .finally(() => {
        if (id === serial.current) wait(false);
      });
  }, []);
  useEffect(refresh, [refresh]);
  const stats = data?.stats;
  const values = stats
    ? [
        String(stats.total_escrows),
        xlm(stats.total_locked),
        xlm(stats.total_released),
        xlm(stats.total_refunded),
      ]
    : [];
  const rows = data?.escrows.filter(
    (e) =>
      filter === "All" ||
      ["Active", "Completed", "Expired"][e.status] === filter,
  );
  return (
    <>
      <header>
        <div className="wrap">
          <div className="top">
            <div className="brand">
              <img src="./orbit.svg" alt="" />
              <div>
                <strong>OrbitEscrow</strong>
                <div>
                  Verifiable Milestone &amp; Artifact-Hash Escrow on Stellar
                  Soroban
                </div>
              </div>
            </div>
            <div className="contract">
              Contract <CopyID label="contract ID" value={net.contract_id} />
              <a
                aria-label="Open contract on Stellar Expert"
                href={net.explorer + "/contract/" + net.contract_id}
                target="_blank"
                rel="noreferrer"
              >
                <ArrowUpRight />
              </a>
            </div>
          </div>
          <nav>
            {[Activity, FlaskConical, Workflow].map((Icon, i) => (
              <button
                key={i}
                aria-current={i === tab ? "page" : undefined}
                onClick={() => change(i)}
              >
                <Icon />
                {tabs[i]}
              </button>
            ))}
          </nav>
        </div>
      </header>
      <main className="wrap">
        <div hidden={tab !== 0}>
          <div className="heading">
            <h1>Protocol overview</h1>
            <div className="network">
              <span className={data ? "online" : ""}>Stellar Testnet</span>
              <code>
                {loading
                  ? "Reading ledger…"
                  : data
                    ? "Ledger #" + data.ledger
                    : "RPC unavailable"}
              </code>
              <button disabled={loading} onClick={refresh}>
                <RefreshCw />
                {error ? "Retry" : "Refresh"}
              </button>
            </div>
          </div>
          {error && <p role="alert">Could not read Soroban RPC. {error}</p>}
          <div className="kpis" aria-live="polite">
            {[Layers, LockKeyhole, ArrowUpRightFromSquare, Undo2].map(
              (Icon, i) => (
                <section key={i}>
                  <span>
                    <Icon />
                    {
                      [
                        "Total Escrows",
                        "Total Locked",
                        "Total Released",
                        "Total Refunded",
                      ][i]
                    }
                  </span>
                  <div>
                    <code>{values[i] ?? "—"}</code>
                    {i > 0 && " XLM"}
                  </div>
                </section>
              ),
            )}
          </div>
          <div className="heading">
            <h2>
              Live escrows <small>Amounts in XLM</small>
            </h2>
            <select
              aria-label="Filter escrow status"
              value={filter}
              onChange={(e) => choose(e.target.value)}
            >
              <option value="All">All statuses</option>
              <option>Active</option>
              <option>Completed</option>
              <option>Expired</option>
            </select>
          </div>
          <section className="ledger">
            <div className="grid titles">
              {columns.map((c) => (
                <span key={c}>{c}</span>
              ))}
            </div>
            {rows?.map((e) => (
              <Row key={String(e.escrow_id)} e={e} />
            ))}
            {!rows?.length && (
              <p role="status">
                {loading
                  ? "Loading Testnet escrows…"
                  : error
                    ? "Escrows unavailable. Retry above."
                    : "No matching escrows."}
              </p>
            )}
          </section>
          <footer>
            Up to 20 recent escrows · Milestones show settled / total{" "}
            <code>1 XLM = 10,000,000 stroops</code>
          </footer>
        </div>
        <div hidden={tab !== 1}>
          <Sandbox refresh={refresh} />
        </div>
        {tab === 2 && <Verification />}
      </main>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
