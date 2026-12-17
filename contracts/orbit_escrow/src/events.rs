use soroban_sdk::{contractevent, Address, BytesN};

#[contractevent]
pub struct EscrowCreated {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub client: Address,
    pub agent: Address,
    pub arbiter: Address,
    pub token: Address,
    pub total_budget: i128,
    pub deadline_ledger: u32,
}

#[contractevent]
pub struct DeliverableSubmitted {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub milestone_idx: u32,
    pub artifact_sha256: BytesN<32>,
    pub metadata_hash: BytesN<32>,
    pub amount: i128,
    pub challenge_until: u32,
}

#[contractevent]
pub struct AttestationVerified {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub milestone_idx: u32,
    pub verifier_pubkey: BytesN<32>,
    pub artifact_sha256: BytesN<32>,
}

#[contractevent]
pub struct MilestoneReleased {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub milestone_idx: u32,
    pub amount: i128,
    pub unused_refund: i128,
}

#[contractevent]
pub struct DisputeOpened {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub milestone_idx: u32,
    pub reason_hash: BytesN<32>,
}

#[contractevent]
pub struct DisputeResolved {
    #[topic]
    pub escrow_id: u64,
    #[topic]
    pub milestone_idx: u32,
    pub agent_payout: i128,
    pub client_refund: i128,
    pub unused_refund: i128,
}

#[contractevent]
pub struct TimeoutRefunded {
    #[topic]
    pub escrow_id: u64,
    pub amount: i128,
}
