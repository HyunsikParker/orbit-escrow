# OrbitEscrow web

Use Node 22.12+ and npm. Run `npm ci`, then `npm run dev`. The demo needs localhost or HTTPS for browser cryptography. No wallet or environment variables are required.

- `npm run check:rpc` reads the deployed Testnet contract, checks for at least four escrows and verifies the first submission on escrow 4. A Testnet reset or storage expiry can invalidate this deployment.
- `npm run check:sandbox` checks six invocation layouts, serializes locally signed transactions and verifies a fixed attestation vector without broadcasting.
- `npm run build` type-checks and writes the relative-path static site to `dist/`. Use `npm run preview` to serve it locally.

Inspector simulations use a public source address without signing. Each refresh shows the latest ledger reported across the two simulations. Protocol totals include unallocated funds in locked balances. XLM conversion assumes the native asset used by this deployment; the contract aggregates raw units across tokens.

The sandbox sends real Testnet transactions only on user action. Keep the tab open until settlement. A reload loses all signing keys. Only the SHA-256 of the original bytes and the hash of a JSON descriptor (escrow ID, milestone index, stroops) accompany a submission. The verifier signs locally; the agent relays the signature. For arbitration, the client freezes the milestone and the arbiter signs a separate settlement. If confirmation is interrupted, check the existing transaction before proceeding.
