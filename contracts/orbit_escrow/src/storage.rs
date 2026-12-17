use crate::{EscrowError, EscrowRecord, MilestoneSubmission, ProtocolStats};
use soroban_sdk::{contracttype, Env};

const THRESHOLD: u32 = 100_000;
const EXTEND_TO: u32 = 518_400;

#[contracttype]
pub(crate) enum DataKey {
    Escrow(u64),
    Milestone(u64, u32),
    NextEscrowId,
    Stats,
}

pub fn next_id(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::NextEscrowId)
        .unwrap_or(1)
}

pub fn save_next_id(env: &Env, id: u64) {
    let store = env.storage().instance();
    store.set(&DataKey::NextEscrowId, &id);
    store.extend_ttl(THRESHOLD, EXTEND_TO);
}

pub fn stats(env: &Env) -> ProtocolStats {
    env.storage()
        .instance()
        .get(&DataKey::Stats)
        .unwrap_or_default()
}

pub fn save_stats(env: &Env, stats: &ProtocolStats) {
    let store = env.storage().instance();
    store.set(&DataKey::Stats, stats);
    store.extend_ttl(THRESHOLD, EXTEND_TO);
}

pub fn escrow(env: &Env, id: u64) -> Result<EscrowRecord, EscrowError> {
    env.storage()
        .persistent()
        .get(&DataKey::Escrow(id))
        .ok_or(EscrowError::EscrowNotFound)
}

pub fn save_escrow(env: &Env, escrow: &EscrowRecord) {
    let key = DataKey::Escrow(escrow.escrow_id);
    let store = env.storage().persistent();
    store.set(&key, escrow);
    store.extend_ttl(&key, THRESHOLD, EXTEND_TO);
}

pub fn has_milestone(env: &Env, id: u64, idx: u32) -> bool {
    env.storage().persistent().has(&DataKey::Milestone(id, idx))
}

pub fn milestone(env: &Env, id: u64, idx: u32) -> Result<MilestoneSubmission, EscrowError> {
    env.storage()
        .persistent()
        .get(&DataKey::Milestone(id, idx))
        .ok_or(EscrowError::MilestoneNotFound)
}

pub fn save_milestone(env: &Env, milestone: &MilestoneSubmission) {
    let key = DataKey::Milestone(milestone.escrow_id, milestone.milestone_idx);
    let store = env.storage().persistent();
    store.set(&key, milestone);
    store.extend_ttl(&key, THRESHOLD, EXTEND_TO);
}
