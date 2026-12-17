#![no_std]

//! The final milestone settlement returns any unused budget to the client
//! immediately, whether released by approval, attestation, timeout of the
//! challenge window, or arbitration. Only the disputed split counts toward
//! the milestone's client_refund. The escrow and protocol totals include both
//! that split and the unused_refund reported in the settlement event.

mod error;
pub mod events;
mod storage;
mod types;

#[cfg(test)]
mod test;

pub use error::EscrowError;
pub use types::*;

use events::*;
use soroban_sdk::{contract, contractimpl, token, Address, Bytes, BytesN, Env, Vec};
use EscrowError::ArithmeticOverflow;

#[contract]
pub struct OrbitEscrowContract;

#[contractimpl]
impl OrbitEscrowContract {
    #[allow(clippy::too_many_arguments)]
    pub fn create_escrow(
        env: Env,
        client: Address,
        agent: Address,
        arbiter: Address,
        verifier_pubkey: BytesN<32>,
        token: Address,
        total_budget: i128,
        per_milestone_cap: i128,
        milestone_count: u32,
        dispute_window_ledgers: u32,
        deadline_ledger: u32,
    ) -> Result<u64, EscrowError> {
        client.require_auth();
        let created_ledger = env.ledger().sequence();
        if total_budget <= 0 {
            return Err(EscrowError::InvalidBudget);
        }
        if per_milestone_cap <= 0 || per_milestone_cap > total_budget {
            return Err(EscrowError::InvalidCap);
        }
        if !(1..=20).contains(&milestone_count) {
            return Err(EscrowError::InvalidMilestoneCount);
        }
        let capacity = per_milestone_cap
            .checked_mul(i128::from(milestone_count))
            .ok_or(ArithmeticOverflow)?;
        if capacity < total_budget {
            return Err(EscrowError::InsufficientCapacity);
        }
        if deadline_ledger <= created_ledger {
            return Err(EscrowError::InvalidDeadline);
        }
        if client == agent || arbiter == client || arbiter == agent {
            return Err(EscrowError::InvalidParties);
        }

        let escrow_id = storage::next_id(&env);
        let next_id = escrow_id.checked_add(1).ok_or(ArithmeticOverflow)?;
        let mut stats = storage::stats(&env);
        stats.total_escrows = stats
            .total_escrows
            .checked_add(1)
            .ok_or(ArithmeticOverflow)?;
        stats.total_locked = add(stats.total_locked, total_budget)?;

        token::Client::new(&env, &token).transfer(
            &client,
            env.current_contract_address(),
            &total_budget,
        );
        let escrow = EscrowRecord {
            escrow_id,
            client,
            agent,
            arbiter,
            verifier_pubkey,
            token,
            total_budget,
            per_milestone_cap,
            milestone_count,
            dispute_window_ledgers,
            created_ledger,
            deadline_ledger,
            locked_in_milestones: 0,
            released_amount: 0,
            refunded_amount: 0,
            settled_milestones: 0,
            status: EscrowStatus::Active,
        };
        storage::save_escrow(&env, &escrow);
        storage::save_next_id(&env, next_id);
        storage::save_stats(&env, &stats);
        EscrowCreated {
            escrow_id,
            client: escrow.client,
            agent: escrow.agent,
            arbiter: escrow.arbiter,
            token: escrow.token,
            total_budget,
            deadline_ledger,
        }
        .publish(&env);
        Ok(escrow_id)
    }

    pub fn submit_deliverable(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
        amount: i128,
        artifact_sha256: BytesN<32>,
        metadata_hash: BytesN<32>,
    ) -> Result<(), EscrowError> {
        let mut escrow = storage::escrow(&env, escrow_id)?;
        escrow.agent.require_auth();
        let submitted_ledger = env.ledger().sequence();
        if escrow.status != EscrowStatus::Active {
            return Err(EscrowError::EscrowNotActive);
        }
        if submitted_ledger > escrow.deadline_ledger {
            return Err(EscrowError::DeadlinePassed);
        }
        if milestone_idx >= escrow.milestone_count {
            return Err(EscrowError::InvalidMilestoneIndex);
        }
        if storage::has_milestone(&env, escrow_id, milestone_idx) {
            return Err(EscrowError::MilestoneAlreadyExists);
        }
        if amount <= 0 {
            return Err(EscrowError::InvalidAmount);
        }
        if amount > escrow.per_milestone_cap {
            return Err(EscrowError::CapExceeded);
        }
        if amount > available(&escrow)? {
            return Err(EscrowError::InsufficientBudget);
        }
        let challenge_until = submitted_ledger
            .checked_add(escrow.dispute_window_ledgers)
            .ok_or(ArithmeticOverflow)?;
        let milestone = MilestoneSubmission {
            escrow_id,
            milestone_idx,
            amount,
            artifact_sha256,
            metadata_hash,
            submitted_ledger,
            challenge_until,
            reason_hash: BytesN::from_array(&env, &[0; 32]),
            agent_payout: 0,
            client_refund: 0,
            status: MilestoneStatus::Submitted,
        };
        escrow.locked_in_milestones = add(escrow.locked_in_milestones, amount)?;
        storage::save_milestone(&env, &milestone);
        storage::save_escrow(&env, &escrow);
        DeliverableSubmitted {
            escrow_id,
            milestone_idx,
            artifact_sha256: milestone.artifact_sha256,
            metadata_hash: milestone.metadata_hash,
            amount,
            challenge_until,
        }
        .publish(&env);
        Ok(())
    }

    pub fn approve_and_release(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
    ) -> Result<i128, EscrowError> {
        let escrow = storage::escrow(&env, escrow_id)?;
        escrow.client.require_auth();
        let milestone = submitted(&env, escrow_id, milestone_idx)?;
        release(&env, escrow, milestone)
    }

    /// Anyone may relay a signature over the raw 75-byte V1 message.
    /// Use a distinct verifier key per deployment: V1 does not encode network or contract ID.
    pub fn release_with_attestation(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
        signature: BytesN<64>,
    ) -> Result<i128, EscrowError> {
        let escrow = storage::escrow(&env, escrow_id)?;
        let milestone = submitted(&env, escrow_id, milestone_idx)?;
        let mut payload = Bytes::from_array(&env, b"ORBIT_ESCROW_V1");
        payload.extend_from_array(&escrow_id.to_be_bytes());
        payload.extend_from_array(&milestone_idx.to_be_bytes());
        payload.extend_from_array(&milestone.amount.to_be_bytes());
        payload.extend_from_array(&milestone.artifact_sha256.to_array());
        // Host verification traps on failure, reverting the entire invocation.
        env.crypto()
            .ed25519_verify(&escrow.verifier_pubkey, &payload, &signature);
        AttestationVerified {
            escrow_id,
            milestone_idx,
            verifier_pubkey: escrow.verifier_pubkey.clone(),
            artifact_sha256: milestone.artifact_sha256.clone(),
        }
        .publish(&env);
        release(&env, escrow, milestone)
    }

    pub fn claim_optimistic_release(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
    ) -> Result<i128, EscrowError> {
        let escrow = storage::escrow(&env, escrow_id)?;
        escrow.agent.require_auth();
        let milestone = submitted(&env, escrow_id, milestone_idx)?;
        if env.ledger().sequence() < milestone.challenge_until {
            return Err(EscrowError::ChallengeWindowOpen);
        }
        release(&env, escrow, milestone)
    }

    pub fn open_dispute(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
        reason_hash: BytesN<32>,
    ) -> Result<(), EscrowError> {
        let escrow = storage::escrow(&env, escrow_id)?;
        escrow.client.require_auth();
        let mut milestone = submitted(&env, escrow_id, milestone_idx)?;
        if env.ledger().sequence() >= milestone.challenge_until {
            return Err(EscrowError::ChallengeWindowClosed);
        }
        milestone.status = MilestoneStatus::Disputed;
        milestone.reason_hash = reason_hash;
        storage::save_milestone(&env, &milestone);
        DisputeOpened {
            escrow_id,
            milestone_idx,
            reason_hash: milestone.reason_hash,
        }
        .publish(&env);
        Ok(())
    }

    pub fn resolve_dispute(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
        agent_payout: i128,
    ) -> Result<(), EscrowError> {
        let escrow = storage::escrow(&env, escrow_id)?;
        escrow.arbiter.require_auth();
        let milestone = storage::milestone(&env, escrow_id, milestone_idx)?;
        if milestone.status != MilestoneStatus::Disputed {
            return Err(EscrowError::NotDisputed);
        }
        if !(0..=milestone.amount).contains(&agent_payout) {
            return Err(EscrowError::InvalidPayout);
        }
        settle(&env, escrow, milestone, agent_payout)
    }

    /// Expiry frees only unallocated funds. Pending work remains settleable.
    pub fn claim_timeout_refund(env: Env, escrow_id: u64) -> Result<i128, EscrowError> {
        let mut escrow = storage::escrow(&env, escrow_id)?;
        escrow.client.require_auth();
        if env.ledger().sequence() <= escrow.deadline_ledger {
            return Err(EscrowError::DeadlineNotPassed);
        }
        let amount = available(&escrow)?;
        if amount <= 0 {
            return Err(EscrowError::NothingToRefund);
        }
        if escrow.locked_in_milestones == 0 {
            escrow.status = EscrowStatus::Expired;
        }
        disburse(&env, &mut escrow, 0, amount)?;
        TimeoutRefunded { escrow_id, amount }.publish(&env);
        Ok(amount)
    }

    pub fn get_escrow(env: Env, escrow_id: u64) -> Result<EscrowRecord, EscrowError> {
        storage::escrow(&env, escrow_id)
    }

    pub fn get_milestone(
        env: Env,
        escrow_id: u64,
        milestone_idx: u32,
    ) -> Result<MilestoneSubmission, EscrowError> {
        storage::milestone(&env, escrow_id, milestone_idx)
    }

    pub fn get_protocol_stats(env: Env) -> ProtocolStats {
        storage::stats(&env)
    }

    pub fn list_recent_escrows(env: Env, limit: u32) -> Vec<EscrowRecord> {
        let mut records = Vec::new(&env);
        let next_id = storage::next_id(&env);
        let start = next_id.saturating_sub(u64::from(limit.min(20))).max(1);
        for id in (start..next_id).rev() {
            if let Ok(record) = storage::escrow(&env, id) {
                records.push_back(record);
            }
        }
        records
    }
}

fn add(a: i128, b: i128) -> Result<i128, EscrowError> {
    a.checked_add(b).ok_or(ArithmeticOverflow)
}

fn subtract(a: i128, b: i128) -> Result<i128, EscrowError> {
    a.checked_sub(b)
        .filter(|value| *value >= 0)
        .ok_or(ArithmeticOverflow)
}

fn available(escrow: &EscrowRecord) -> Result<i128, EscrowError> {
    let remaining = subtract(escrow.total_budget, escrow.released_amount)?;
    subtract(
        subtract(remaining, escrow.refunded_amount)?,
        escrow.locked_in_milestones,
    )
}

fn submitted(env: &Env, id: u64, idx: u32) -> Result<MilestoneSubmission, EscrowError> {
    let milestone = storage::milestone(env, id, idx)?;
    if milestone.status != MilestoneStatus::Submitted {
        return Err(EscrowError::NotSubmitted);
    }
    Ok(milestone)
}

fn release(
    env: &Env,
    escrow: EscrowRecord,
    milestone: MilestoneSubmission,
) -> Result<i128, EscrowError> {
    let amount = milestone.amount;
    settle(env, escrow, milestone, amount)?;
    Ok(amount)
}

/// While the current amount is still reserved, available() is exactly the
/// unused budget. Return it on the last settlement, separately from any split.
fn settle(
    env: &Env,
    mut escrow: EscrowRecord,
    mut milestone: MilestoneSubmission,
    agent_payout: i128,
) -> Result<(), EscrowError> {
    let escrow_id = escrow.escrow_id;
    let milestone_idx = milestone.milestone_idx;
    let client_refund = subtract(milestone.amount, agent_payout)?;
    escrow.settled_milestones = escrow
        .settled_milestones
        .checked_add(1)
        .ok_or(ArithmeticOverflow)?;
    let unused_refund = if escrow.settled_milestones == escrow.milestone_count {
        available(&escrow)?
    } else {
        0
    };
    escrow.locked_in_milestones = subtract(escrow.locked_in_milestones, milestone.amount)?;
    let resolved = milestone.status == MilestoneStatus::Disputed;
    milestone.status = if resolved {
        MilestoneStatus::Resolved
    } else {
        MilestoneStatus::Released
    };
    milestone.agent_payout = agent_payout;
    milestone.client_refund = client_refund;
    storage::save_milestone(env, &milestone);
    disburse(
        env,
        &mut escrow,
        agent_payout,
        add(client_refund, unused_refund)?,
    )?;
    if resolved {
        DisputeResolved {
            escrow_id,
            milestone_idx,
            agent_payout,
            client_refund,
            unused_refund,
        }
        .publish(env);
    } else {
        MilestoneReleased {
            escrow_id,
            milestone_idx,
            amount: agent_payout,
            unused_refund,
        }
        .publish(env);
    }
    Ok(())
}

/// Apply each outflow once to both ledgers; a failed token call rolls back all writes.
fn disburse(
    env: &Env,
    escrow: &mut EscrowRecord,
    payout: i128,
    refund: i128,
) -> Result<(), EscrowError> {
    escrow.released_amount = add(escrow.released_amount, payout)?;
    escrow.refunded_amount = add(escrow.refunded_amount, refund)?;
    if escrow.status == EscrowStatus::Active
        && add(escrow.released_amount, escrow.refunded_amount)? == escrow.total_budget
    {
        escrow.status = EscrowStatus::Completed;
    }

    let mut stats = storage::stats(env);
    stats.total_locked = subtract(stats.total_locked, add(payout, refund)?)?;
    stats.total_released = add(stats.total_released, payout)?;
    stats.total_refunded = add(stats.total_refunded, refund)?;
    storage::save_stats(env, &stats);
    storage::save_escrow(env, escrow);

    let token = token::Client::new(env, &escrow.token);
    let contract = env.current_contract_address();
    if payout > 0 {
        token.transfer(&contract, &escrow.agent, &payout);
    }
    if refund > 0 {
        token.transfer(&contract, &escrow.client, &refund);
    }
    Ok(())
}
