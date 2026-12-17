use soroban_sdk::{contracttype, Address, BytesN};

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum EscrowStatus {
    Active = 0,
    Completed = 1,
    Expired = 2,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum MilestoneStatus {
    Submitted = 0,
    Released = 1,
    Disputed = 2,
    Resolved = 3,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EscrowRecord {
    pub escrow_id: u64,
    pub client: Address,
    pub agent: Address,
    pub arbiter: Address,
    pub verifier_pubkey: BytesN<32>,
    pub token: Address,
    pub total_budget: i128,
    pub per_milestone_cap: i128,
    pub milestone_count: u32,
    pub dispute_window_ledgers: u32,
    pub created_ledger: u32,
    pub deadline_ledger: u32,
    /// Only submitted and disputed amounts, not the entire token balance.
    pub locked_in_milestones: i128,
    pub released_amount: i128,
    pub refunded_amount: i128,
    pub settled_milestones: u32,
    pub status: EscrowStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MilestoneSubmission {
    pub escrow_id: u64,
    pub milestone_idx: u32,
    pub amount: i128,
    pub artifact_sha256: BytesN<32>,
    pub metadata_hash: BytesN<32>,
    pub submitted_ledger: u32,
    pub challenge_until: u32,
    pub reason_hash: BytesN<32>,
    pub agent_payout: i128,
    /// The disputed amount returned to the client, excluding unused budget.
    pub client_refund: i128,
    pub status: MilestoneStatus,
}

#[contracttype]
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct ProtocolStats {
    pub total_escrows: u64,
    /// All funds still held, including unallocated budget. Amounts are raw token units.
    pub total_locked: i128,
    pub total_released: i128,
    pub total_refunded: i128,
}
