# OrbitEscrow

Milestone-capped, artifact-hash escrow protocol on Stellar Soroban for autonomous agent and contractor settlement.

- Live Testnet Web App: https://hyunsikparker.github.io/orbit-escrow/
- Testnet Contract ID: `CBWNFNHMPL765ZS4D4YLBCPZJ53VHQOSGD2DIKJFJG5MYTNKZJZCHBZE` ([Stellar Expert](https://stellar.expert/explorer/testnet/contract/CBWNFNHMPL765ZS4D4YLBCPZJ53VHQOSGD2DIKJFJG5MYTNKZJZCHBZE))
- Native XLM SAC (Testnet): `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`

---

## Problem and Design

When a team delegates bounded engineering or data tasks to an autonomous software agent, handing over a funded hot wallet creates open-ended spend risk, while manual invoicing breaks automation. OrbitEscrow moves settlement rules into a Soroban smart contract using SEP-41 token transfers (including the native XLM Stellar Asset Contract):

1. Per-milestone budget caps: A client locks `total_budget` once with a strict `per_milestone_cap`, `milestone_count` (1-20), `dispute_window_ledgers`, and `deadline_ledger`.
2. On-chain deliverable commitment: The agent submits a 32-byte `artifact_sha256` and `metadata_hash` for each milestone. Only hashes are stored on-chain.
3. Three settlement paths:
   - Ed25519 verifier attestation (`release_with_attestation`): Anyone can relay a 64-byte Ed25519 signature over the canonical 75-byte payload (`"ORBIT_ESCROW_V1" || escrow_id (8B BE) || milestone_idx (4B BE) || amount (16B BE) || artifact_sha256 (32B)`). The contract verifies it on-chain with `env.crypto().ed25519_verify` and releases funds without requiring the client to come back online.
   - Direct client approval (`approve_and_release`): The client releases a submitted milestone immediately.
   - Optimistic release (`claim_optimistic_release`): If the client does not open a dispute before `challenge_until`, the agent claims settlement on-chain.
4. Dispute freeze and timeout refund: Within the challenge window, the client can freeze a milestone (`open_dispute`). The designated arbiter splits that milestone between agent and client (`resolve_dispute`), preserving exact token conservation (`agent_payout + client_refund == milestone.amount`). After `deadline_ledger`, any unencumbered budget is refundable to the client (`claim_timeout_refund`). When the final milestone settles, any remaining unspent budget returns to the client automatically.

---

## Live Stellar Testnet Verification

All 14 deployment and lifecycle transactions below ran on `Test SDF Network ; September 2015` and confirmed `successful: true` on Horizon Testnet. Compiled WASM size is `20,415` bytes (SHA-256 `393e7ec30225f677817c8057eb3b3921118209eea6988009c9fb4fe854acc76a`).

| Scenario | Operation | Escrow | Testnet Transaction |
| --- | --- | --- | --- |
| Deploy | Upload WASM | N/A | [`a33c446c...19f443`](https://stellar.expert/explorer/testnet/tx/a33c446c2e7c2b59ad10c20f0de7538c5d1a23f62a06c3743552d7a1b319f443) |
| Deploy | Instantiate Contract | N/A | [`cd0b3176...4f41ab`](https://stellar.expert/explorer/testnet/tx/cd0b317634d4e74d3a935a5da45c12bd48c9248fbe25aeaf3cb6c44f4a4f41ab) |
| 1. Ed25519 Attestation | `create_escrow` (100 XLM, cap 60 XLM) | #1 | [`a6336dcc...050a626`](https://stellar.expert/explorer/testnet/tx/a6336dccf983283cb869cf32151a302ccf69e0e7ee01c285f48de7922050a626) |
| 1. Ed25519 Attestation | `submit_deliverable` (m0, 50 XLM) | #1 | [`ac05ba74...129c68`](https://stellar.expert/explorer/testnet/tx/ac05ba747dd5980aa6a57b107c1fc8235e0ca1d8dc14bfe20a463d742c129c68) |
| 1. Ed25519 Attestation | `release_with_attestation` (50 XLM) | #1 | [`5bb5e373...f177b9`](https://stellar.expert/explorer/testnet/tx/5bb5e37314398d6a71bab8101537c305caf96e5d2235470cd2a064eed7f177b9) |
| 2. Client Approval | `create_escrow` (40 XLM) | #2 | [`a413c72b...10a14c`](https://stellar.expert/explorer/testnet/tx/a413c72b126cae1b4334bfeee37e65ffd71b0152a0c639eff90b52686810a14c) |
| 2. Client Approval | `submit_deliverable` (m0, 40 XLM) | #2 | [`0f6513c2...dcfc3b`](https://stellar.expert/explorer/testnet/tx/0f6513c21bc51d484332ac81229bb934cb1bc4b3daab4a6b6afd43617bdcfc3b) |
| 2. Client Approval | `approve_and_release` (40 XLM) | #2 | [`0ea7eeb6...cbcdea`](https://stellar.expert/explorer/testnet/tx/0ea7eeb6d5f945ad75dd3b322480a53c6284db2867ffcb797d19e50472cbcdea) |
| 3. Dispute 60/40 Split | `create_escrow` (50 XLM) | #3 | [`f74a862f...addb45`](https://stellar.expert/explorer/testnet/tx/f74a862f40f861a68223bf2479f7c2f32d4cb51e2c5b058ec77f89fb53addb45) |
| 3. Dispute 60/40 Split | `submit_deliverable` (m0, 50 XLM) | #3 | [`7adb62c8...b1d2e9`](https://stellar.expert/explorer/testnet/tx/7adb62c886d1a0ae5d397f1c67434d74f9faed9f559236ea88b94fb0aab1d2e9) |
| 3. Dispute 60/40 Split | `open_dispute` (client freeze) | #3 | [`96cb18d3...1000cc`](https://stellar.expert/explorer/testnet/tx/96cb18d3e0d2a4371ad42dc41d298ad92e9490ac5ac1d6a9de9d12e8b31000cc) |
| 3. Dispute 60/40 Split | `resolve_dispute` (30 XLM / 20 XLM) | #3 | [`e2c4ed8e...ed48e0`](https://stellar.expert/explorer/testnet/tx/e2c4ed8e64d5947eccd1a5e30b922f2c0dad77b31439ca56548cce0da2ed48e0) |
| 4. Active Open Escrow | `create_escrow` (80 XLM, cap 50 XLM) | #4 | [`118e4a3d...4eb65`](https://stellar.expert/explorer/testnet/tx/118e4a3d93419c418ae545a3cb10e78dc8ddd8fa7217e707c96a6c1b54c4eb65) |
| 4. Active Open Escrow | `submit_deliverable` (m0, 45 XLM) | #4 | [`9cd37e3c...1f9d7`](https://stellar.expert/explorer/testnet/tx/9cd37e3c57b41b389b74fe58f9fe0c6085681ff335e090daeb9a3ec6b041f9d7) |

On-chain `get_protocol_stats` after these four escrows (`270 XLM` total deposited):
- `total_escrows`: `4`
- `total_released`: `120 XLM` (`1,200,000,000` stroops)
- `total_refunded`: `20 XLM` (`200,000,000` stroops)
- `total_locked`: `130 XLM` (`1,300,000,000` stroops)

---

## Repository Structure

```text
Cargo.toml                          # Rust workspace (soroban-sdk 29)
contracts/orbit_escrow/src/
  lib.rs                            # 12 public contract entrypoints
  types.rs                          # EscrowRecord, MilestoneSubmission, ProtocolStats
  error.rs                          # Typed EscrowError enum (no unwrap/expect in contract)
  storage.rs                        # Persistent + instance storage with TTL extension
  events.rs                         # Structured Soroban contract events
  test.rs                           # 27 unit, WASM, and adversarial rollback tests
web/
  src/config/testnet.ts             # Verified Testnet contract ID and 14-tx ledger
  src/                              # React + TypeScript live RPC inspector and Testnet sandbox
```

---

## Run Locally

### Prerequisites
- Rust toolchain with `wasm32v1-none` target (`rustup target add wasm32v1-none`)
- Stellar CLI (`stellar` 30.x)
- Node.js 22+ and npm

### 1. Run Contract Tests (27 tests)

```bash
cargo test
```

### 2. Build Optimized WASM

```bash
stellar contract build
```

Output: `target/wasm32v1-none/release/orbit_escrow.wasm` (`20,415` bytes).

### 3. Query the Live Testnet Contract

```bash
stellar contract invoke \
  --id CBWNFNHMPL765ZS4D4YLBCPZJ53VHQOSGD2DIKJFJG5MYTNKZJZCHBZE \
  --network testnet \
  --send=no \
  -- get_protocol_stats
```

### 4. Run the Web Explorer and Sandbox

```bash
cd web
npm ci
npm run dev
```

No `.env` file or API key is required. All RPC calls target public Stellar Testnet endpoints (`https://soroban-testnet.stellar.org`, `https://horizon-testnet.stellar.org`, `https://friendbot.stellar.org`).

---

## Scope Notes

- Network: Deployed and verified on Stellar Testnet only; not audited for Mainnet value custody.
- Interactive Sandbox: The browser sandbox generates ephemeral Testnet keypairs in page memory and funds them via Friendbot so judges can run live on-chain transactions without installing a wallet extension. Ephemeral keys are never persisted or transmitted outside Stellar Testnet signing.

## License

MIT (`LICENSE`).
