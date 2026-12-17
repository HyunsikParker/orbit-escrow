import { net, historyRows } from "./config/testnet";
import { Tx, CopyID } from "./common";
export function Verification() {
  return (
    <>
      <h1>Verification &amp; Architecture</h1>
      <section className="architecture">
        <div>
          <h2>Settlement paths</h2>
          <svg
            viewBox="0 0 440 242"
            role="img"
            aria-label="Active escrow accepts submissions. Release directly or dispute then resolve. Timeout refunds unallocated funds."
          >
            <defs>
              <marker
                id="arrow"
                markerWidth="7"
                markerHeight="7"
                refX="6"
                refY="3"
                orient="auto"
              >
                <path fill="#0B5FFF" d="M0 0L6 3L0 6Z" />
              </marker>
            </defs>
            {[
              "M119 38H160",
              "M277 38H318",
              "M219 59V116",
              "M277 137H318",
              "M60 59V194",
              "M161 215H318",
            ].map((d) => (
              <path
                key={d}
                d={d}
                fill="none"
                stroke="#0B5FFF"
                strokeWidth="1.6"
                markerEnd="url(#arrow)"
              />
            ))}
            {[
              "Active",
              "Submitted",
              "Released",
              "Disputed",
              "Resolved",
              "TimeoutRefunded",
              "Expired",
            ].map((s, i) => (
              <g
                key={s}
                transform={
                  "translate(" +
                  [3, 161, 319, 161, 319, 3, 319][i] +
                  " " +
                  [17, 17, 17, 116, 116, 194, 194][i] +
                  ")"
                }
              >
                <rect
                  width={i === 5 ? 158 : 116}
                  height="42"
                  rx="6"
                  fill="#f7f7f5"
                  stroke="#c8cec7"
                />
                <text x={i === 5 ? 79 : 58} y="26" textAnchor="middle">
                  {s}
                </text>
              </g>
            ))}
          </svg>
          <p>
            After the deadline, TimeoutRefunded returns only unallocated funds.
            The escrow expires if nothing is reserved. Pending milestones can
            still settle.
          </p>
        </div>
        <div>
          <h2>Contract invariants</h2>
          <p>
            <b>Conservation.</b> Budget = locked + released + refunded. Final
            settlement returns unused funds to the client.
          </p>
          <p>
            <b>Cap.</b> Each submission must fit both the milestone cap and the
            unallocated budget.
          </p>
          <p>
            <b>Ed25519.</b> Soroban verifies 75 bytes:{" "}
            <code>ORBIT_ESCROW_V1</code>, big-endian ID (8), index (4), amount
            (16) and SHA-256 (32). Use distinct verifier keys per deployment. V1
            omits network and contract IDs.
          </p>
          <p>
            <b>Arithmetic.</b> The contract checks <code>i128</code> operations
            and makes zero <code>unwrap()</code> calls in production.
          </p>
        </div>
      </section>
      <section>
        <h2>Deployment</h2>
        <p>
          WASM SHA-256 · 20,415 bytes
          <br />
          <code>{net.wasm_sha256}</code>
        </p>
        <p>
          Native XLM SAC
          <br />
          <code>{net.native_xlm_sac}</code>
        </p>
        <div className="parties">
          {Object.entries(net.actors).map(([k, v]) => (
            <span key={k}>
              {k} <CopyID label={k} value={v} />
            </span>
          ))}
        </div>
      </section>
      <section>
        <h2>Verified Testnet Transaction Ledger</h2>
        <p>14 successful transactions confirmed by Horizon at deployment.</p>
        {historyRows.map(([name, note, hash]) => (
          <div className="line" key={hash}>
            <code>{name}</code>
            <span>{note}</span>
            <Tx hash={hash} />
          </div>
        ))}
      </section>
    </>
  );
}
