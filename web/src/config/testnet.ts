export const net = {
  network: "Test SDF Network ; September 2015",
  rpc_url: "https://soroban-testnet.stellar.org",
  horizon_url: "https://horizon-testnet.stellar.org",
  contract_id: "CBWNFNHMPL765ZS4D4YLBCPZJ53VHQOSGD2DIKJFJG5MYTNKZJZCHBZE",
  native_xlm_sac: "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
  wasm_sha256:
    "393e7ec30225f677817c8057eb3b3921118209eea6988009c9fb4fe854acc76a",
  wasm_bytes: 20415,
  friendbot: "https://friendbot.stellar.org",
  explorer: "https://stellar.expert/explorer/testnet",
  actors: {
    client: "GDAM4MX5NPUYFBX552LLIAYJITSYPPGMCGZNQUM5HHG7P2MWOFUC23RB",
    agent: "GC6M2AJ5OV4SI3ARF7J3XC4ZZMISHPN4TMVRH47ODXI6WUQO7B42JTIC",
    arbiter: "GDGJ2HVV7OAKF2NLIGFESN3XK5XEDMFNGRKQAPBO77FJWYRODOKA37WU",
  },
} as const;
export const historyRows = [
  [
    "Upload WASM",
    "20,415 bytes",
    "a33c446c2e7c2b59ad10c20f0de7538c5d1a23f62a06c3743552d7a1b319f443",
  ],
  [
    "Deploy contract",
    "OrbitEscrow",
    "cd0b317634d4e74d3a935a5da45c12bd48c9248fbe25aeaf3cb6c44f4a4f41ab",
  ],
  [
    "#1  create_escrow",
    "100 XLM · 2 milestones · 60 XLM cap",
    "a6336dccf983283cb869cf32151a302ccf69e0e7ee01c285f48de7922050a626",
  ],
  [
    "#1  submit_deliverable",
    "m0 · 50 XLM",
    "ac05ba747dd5980aa6a57b107c1fc8235e0ca1d8dc14bfe20a463d742c129c68",
  ],
  [
    "#1  release_with_attestation",
    "Ed25519 · 50 XLM",
    "5bb5e37314398d6a71bab8101537c305caf96e5d2235470cd2a064eed7f177b9",
  ],
  [
    "#2  create_escrow",
    "40 XLM · 1 milestone",
    "a413c72b126cae1b4334bfeee37e65ffd71b0152a0c639eff90b52686810a14c",
  ],
  [
    "#2  submit_deliverable",
    "m0 · 40 XLM",
    "0f6513c21bc51d484332ac81229bb934cb1bc4b3daab4a6b6afd43617bdcfc3b",
  ],
  [
    "#2  approve_and_release",
    "Client · 40 XLM",
    "0ea7eeb6d5f945ad75dd3b322480a53c6284db2867ffcb797d19e50472cbcdea",
  ],
  [
    "#3  create_escrow",
    "50 XLM · 1 milestone",
    "f74a862f40f861a68223bf2479f7c2f32d4cb51e2c5b058ec77f89fb53addb45",
  ],
  [
    "#3  submit_deliverable",
    "m0 · 50 XLM",
    "7adb62c886d1a0ae5d397f1c67434d74f9faed9f559236ea88b94fb0aab1d2e9",
  ],
  [
    "#3  open_dispute",
    "Client froze m0",
    "96cb18d3e0d2a4371ad42dc41d298ad92e9490ac5ac1d6a9de9d12e8b31000cc",
  ],
  [
    "#3  resolve_dispute",
    "Agent 30 XLM · Client 20 XLM",
    "e2c4ed8e64d5947eccd1a5e30b922f2c0dad77b31439ca56548cce0da2ed48e0",
  ],
  [
    "#4  create_escrow",
    "80 XLM · 2 milestones",
    "118e4a3d93419c418ae545a3cb10e78dc8ddd8fa7217e707c96a6c1b54c4eb65",
  ],
  [
    "#4  submit_deliverable",
    "m0 · 45 XLM",
    "9cd37e3c57b41b389b74fe58f9fe0c6085681ff335e090daeb9a3ec6b041f9d7",
  ],
] as const;
