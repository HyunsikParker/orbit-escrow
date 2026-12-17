use super::*;
use ed25519_dalek::{Signer, SigningKey};
use soroban_sdk::{
    events::Event,
    testutils::{
        storage::{Instance, Persistent},
        Address as _, BytesN as _, EnvTestConfig, Events as _, IssuerFlags, Ledger,
    },
    token::StellarAssetClient,
    InvokeError,
};
use EscrowError::*;

const START: u32 = 100;
const DEADLINE: u32 = 200;
const WINDOW: u32 = 10;
const FUNDS: i128 = 10_000;

struct Fixture {
    env: Env,
    contract: Address,
    client: Address,
    agent: Address,
    arbiter: Address,
    token: Address,
    verifier: SigningKey,
}

impl Fixture {
    fn new() -> Self {
        let env = Env::new_with_config(EnvTestConfig {
            capture_snapshot_at_drop: false,
        });
        env.ledger().set_sequence_number(START);
        env.mock_all_auths();
        let contract = env.register(OrbitEscrowContract, ());
        let client = Address::generate(&env);
        let agent = Address::generate(&env);
        let arbiter = Address::generate(&env);
        let asset = env.register_stellar_asset_contract_v2(Address::generate(&env));
        asset.issuer().set_flag(IssuerFlags::RevocableFlag);
        let token = asset.address();
        StellarAssetClient::new(&env, &token).mint(&client, &FUNDS);
        let verifier = SigningKey::from_bytes(&BytesN::random(&env).to_array());
        Self {
            env,
            contract,
            client,
            agent,
            arbiter,
            token,
            verifier,
        }
    }

    fn api(&self) -> OrbitEscrowContractClient<'_> {
        OrbitEscrowContractClient::new(&self.env, &self.contract)
    }

    fn public_key(&self) -> BytesN<32> {
        BytesN::from_array(&self.env, &self.verifier.verifying_key().to_bytes())
    }

    fn hash(&self, byte: u8) -> BytesN<32> {
        BytesN::from_array(&self.env, &[byte; 32])
    }

    fn create(&self, budget: i128, cap: i128, count: u32) -> u64 {
        self.api().create_escrow(
            &self.client,
            &self.agent,
            &self.arbiter,
            &self.public_key(),
            &self.token,
            &budget,
            &cap,
            &count,
            &WINDOW,
            &DEADLINE,
        )
    }

    fn submit(&self, id: u64, idx: u32, amount: i128) {
        self.api()
            .submit_deliverable(&id, &idx, &amount, &self.hash(1), &self.hash(2));
    }

    fn assert_auth(&self, party: &Address) {
        let auths = self.env.auths();
        assert_eq!(auths.len(), 1);
        assert_eq!(&auths[0].0, party);
    }

    fn assert_funds(&self, count: u64, locked: i128, released: i128, refunded: i128) {
        assert_eq!(
            self.api().get_protocol_stats(),
            ProtocolStats {
                total_escrows: count,
                total_locked: locked,
                total_released: released,
                total_refunded: refunded,
            }
        );
        let token = token::Client::new(&self.env, &self.token);
        assert_eq!(token.balance(&self.contract), locked);
        assert_eq!(token.balance(&self.agent), released);
        assert_eq!(token.balance(&self.client), FUNDS - locked - released);
    }

    // Independent fixed-offset encoder for a verifier, not a call to contract code.
    fn signature(&self, id: u64, idx: u32, amount: i128, hash: &BytesN<32>) -> BytesN<64> {
        let mut message = [0u8; 75];
        message[..15].copy_from_slice(b"ORBIT_ESCROW_V1");
        message[15..23].copy_from_slice(&id.to_be_bytes());
        message[23..27].copy_from_slice(&idx.to_be_bytes());
        message[27..43].copy_from_slice(&amount.to_be_bytes());
        message[43..].copy_from_slice(&hash.to_array());
        BytesN::from_array(&self.env, &self.verifier.sign(&message).to_bytes())
    }
}

#[test]
fn deposit_and_client_approval_transfer_real_tokens() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.assert_auth(&f.client);
    assert_eq!(id, 1);
    assert_eq!(
        api.get_escrow(&id),
        EscrowRecord {
            escrow_id: id,
            client: f.client.clone(),
            agent: f.agent.clone(),
            arbiter: f.arbiter.clone(),
            token: f.token.clone(),
            verifier_pubkey: f.public_key(),
            total_budget: 100,
            per_milestone_cap: 100,
            milestone_count: 1,
            dispute_window_ledgers: WINDOW,
            created_ledger: START,
            deadline_ledger: DEADLINE,
            locked_in_milestones: 0,
            released_amount: 0,
            refunded_amount: 0,
            settled_milestones: 0,
            status: EscrowStatus::Active,
        }
    );
    f.assert_funds(1, 100, 0, 0);
    f.submit(id, 0, 100);
    f.assert_auth(&f.agent);
    assert_eq!(
        api.get_milestone(&id, &0),
        MilestoneSubmission {
            escrow_id: id,
            milestone_idx: 0,
            amount: 100,
            artifact_sha256: f.hash(1),
            metadata_hash: f.hash(2),
            submitted_ledger: START,
            challenge_until: START + WINDOW,
            reason_hash: f.hash(0),
            agent_payout: 0,
            client_refund: 0,
            status: MilestoneStatus::Submitted,
        }
    );
    assert_eq!(api.get_escrow(&id).locked_in_milestones, 100);
    assert_eq!(api.approve_and_release(&id, &0), 100);
    f.assert_auth(&f.client);
    let m = api.get_milestone(&id, &0);
    assert_eq!(
        (m.status, m.agent_payout, m.client_refund),
        (MilestoneStatus::Released, 100, 0)
    );
    let e = api.get_escrow(&id);
    assert_eq!(
        (e.status, e.locked_in_milestones, e.settled_milestones),
        (EscrowStatus::Completed, 0, 1)
    );
    f.assert_funds(1, 0, 100, 0);
}

#[test]
fn creation_rejects_invalid_limits_and_checked_cap_overflow() {
    let f = Fixture::new();
    for (budget, cap, count, deadline, error) in [
        (0, 1, 1, DEADLINE, InvalidBudget),
        (-1, 1, 1, DEADLINE, InvalidBudget),
        (100, 0, 1, DEADLINE, InvalidCap),
        (100, 101, 1, DEADLINE, InvalidCap),
        (100, 100, 0, DEADLINE, InvalidMilestoneCount),
        (100, 100, 21, DEADLINE, InvalidMilestoneCount),
        (100, 49, 2, DEADLINE, InsufficientCapacity),
        (i128::MAX, i128::MAX, 2, DEADLINE, ArithmeticOverflow),
        (100, 100, 1, START, InvalidDeadline),
        (100, 100, 1, START - 1, InvalidDeadline),
    ] {
        assert_eq!(
            f.api().try_create_escrow(
                &f.client,
                &f.agent,
                &f.arbiter,
                &f.public_key(),
                &f.token,
                &budget,
                &cap,
                &count,
                &WINDOW,
                &deadline
            ),
            Err(Ok(error))
        );
    }
    f.assert_funds(0, 0, 0, 0);
    assert_eq!(f.create(100, 5, 20), 1);
}

#[test]
fn all_pairs_of_roles_must_be_distinct() {
    let f = Fixture::new();
    for (agent, arbiter) in [
        (&f.client, &f.arbiter),
        (&f.agent, &f.client),
        (&f.agent, &f.agent),
    ] {
        assert_eq!(
            f.api().try_create_escrow(
                &f.client,
                agent,
                arbiter,
                &f.public_key(),
                &f.token,
                &100,
                &100,
                &1,
                &WINDOW,
                &DEADLINE
            ),
            Err(Ok(InvalidParties))
        );
    }
    f.assert_funds(0, 0, 0, 0);
}

#[test]
fn failed_deposit_does_not_allocate_an_id_or_credit_stats() {
    let f = Fixture::new();
    assert!(f
        .api()
        .try_create_escrow(
            &f.client,
            &f.agent,
            &f.arbiter,
            &f.public_key(),
            &f.token,
            &(FUNDS + 1),
            &(FUNDS + 1),
            &1,
            &WINDOW,
            &DEADLINE
        )
        .is_err());
    f.assert_funds(0, 0, 0, 0);
    assert_eq!(f.create(100, 100, 1), 1);
}

#[test]
fn failed_second_transfer_rolls_back_agent_payment_and_settlement() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    api.open_dispute(&id, &0, &f.hash(3));
    let escrow = api.get_escrow(&id);
    let milestone = api.get_milestone(&id, &0);
    let issuer = StellarAssetClient::new(&f.env, &f.token);
    issuer.set_authorized(&f.client, &false);
    assert!(api.try_resolve_dispute(&id, &0, &60).is_err());
    assert!(f.env.events().all().events().is_empty());
    assert_eq!(api.get_escrow(&id), escrow);
    assert_eq!(api.get_milestone(&id, &0), milestone);
    f.assert_funds(1, 100, 0, 0);
    issuer.set_authorized(&f.client, &true);
    api.resolve_dispute(&id, &0, &60);
    f.assert_funds(1, 0, 60, 40);
}

#[test]
fn missing_records_and_empty_listing() {
    let f = Fixture::new();
    assert_eq!(f.api().try_get_escrow(&77), Err(Ok(EscrowNotFound)));
    assert_eq!(
        f.api().try_get_milestone(&77, &1),
        Err(Ok(MilestoneNotFound))
    );
    assert!(f.api().list_recent_escrows(&20).is_empty());
    f.assert_funds(0, 0, 0, 0);
}

#[test]
fn invalid_submission_cannot_overwrite_work() {
    let f = Fixture::new();
    let id = f.create(100, 60, 2);
    f.submit(id, 0, 50);
    for (idx, amount, error) in [
        (2, 1, InvalidMilestoneIndex),
        (0, 1, MilestoneAlreadyExists),
        (1, 0, InvalidAmount),
        (1, -1, InvalidAmount),
        (1, 61, CapExceeded),
    ] {
        assert_eq!(
            f.api()
                .try_submit_deliverable(&id, &idx, &amount, &f.hash(3), &f.hash(4)),
            Err(Ok(error))
        );
    }
    assert_eq!(f.api().get_escrow(&id).locked_in_milestones, 50);
    assert_eq!(f.api().get_milestone(&id, &0).artifact_sha256, f.hash(1));
}

#[test]
fn budget_excludes_disputed_released_and_refunded_amounts() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 80, 3);
    f.submit(id, 0, 60);
    api.open_dispute(&id, &0, &f.hash(3));
    for unresolved in [true, false] {
        if !unresolved {
            api.resolve_dispute(&id, &0, &30);
        }
        assert_eq!(
            api.try_submit_deliverable(&id, &1, &41, &f.hash(1), &f.hash(2)),
            Err(Ok(InsufficientBudget))
        );
    }
    f.submit(id, 1, 40);
    assert_eq!(
        api.try_submit_deliverable(&id, &2, &1, &f.hash(1), &f.hash(2)),
        Err(Ok(InsufficientBudget))
    );
    api.approve_and_release(&id, &1);
    assert_eq!(api.get_escrow(&id).status, EscrowStatus::Completed);
    assert_eq!(
        api.try_submit_deliverable(&id, &2, &1, &f.hash(1), &f.hash(2)),
        Err(Ok(EscrowNotActive))
    );
    f.assert_funds(1, 0, 70, 30);
}

#[test]
fn challenge_ledger_overflow_rolls_back_submission() {
    let f = Fixture::new();
    let api = f.api();
    let id = api.create_escrow(
        &f.client,
        &f.agent,
        &f.arbiter,
        &f.public_key(),
        &f.token,
        &100,
        &100,
        &1,
        &u32::MAX,
        &DEADLINE,
    );
    assert_eq!(
        api.try_submit_deliverable(&id, &0, &50, &f.hash(1), &f.hash(2)),
        Err(Ok(ArithmeticOverflow))
    );
    assert_eq!(api.get_escrow(&id).locked_in_milestones, 0);
    assert_eq!(api.try_get_milestone(&id, &0), Err(Ok(MilestoneNotFound)));
}

#[test]
fn unsigned_calls_cannot_fund_or_move_funds_or_change_work() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 50, 3);
    f.submit(id, 0, 25);
    f.submit(id, 1, 25);
    api.open_dispute(&id, &1, &f.hash(3));
    f.env.set_auths(&[]);
    let denied = Err(InvokeError::Abort);
    assert_eq!(
        api.try_create_escrow(
            &f.client,
            &f.agent,
            &f.arbiter,
            &f.public_key(),
            &f.token,
            &100,
            &100,
            &1,
            &WINDOW,
            &DEADLINE
        ),
        Err(denied)
    );
    assert_eq!(
        api.try_submit_deliverable(&id, &2, &25, &f.hash(1), &f.hash(2)),
        Err(denied)
    );
    assert_eq!(api.try_approve_and_release(&id, &0), Err(denied));
    assert_eq!(api.try_open_dispute(&id, &0, &f.hash(4)), Err(denied));
    assert_eq!(api.try_resolve_dispute(&id, &1, &10), Err(denied));
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    assert_eq!(api.try_claim_optimistic_release(&id, &0), Err(denied));
    assert_eq!(api.try_claim_timeout_refund(&id), Err(denied));
    assert_eq!(api.get_escrow(&id).locked_in_milestones, 50);
    assert_eq!(
        api.get_milestone(&id, &0).status,
        MilestoneStatus::Submitted
    );
    assert_eq!(api.get_milestone(&id, &1).status, MilestoneStatus::Disputed);
    f.assert_funds(1, 100, 0, 0);
}

#[test]
fn real_ed25519_signature_allows_permissionless_relay_and_emits_both_events() {
    let f = Fixture::new();
    let id = f.create(500, 300, 2);
    f.submit(id, 1, 257);
    let signature = f.signature(id, 1, 257, &f.hash(1));
    f.env.set_auths(&[]);
    assert_eq!(f.api().release_with_attestation(&id, &1, &signature), 257);
    assert!(f.env.auths().is_empty());
    assert_eq!(
        f.env.events().all().filter_by_contract(&f.contract),
        [
            AttestationVerified {
                escrow_id: id,
                milestone_idx: 1,
                verifier_pubkey: f.public_key(),
                artifact_sha256: f.hash(1)
            }
            .to_xdr(&f.env, &f.contract),
            MilestoneReleased {
                escrow_id: id,
                milestone_idx: 1,
                amount: 257,
                unused_refund: 0
            }
            .to_xdr(&f.env, &f.contract),
        ]
    );
    assert_eq!(
        f.api().try_release_with_attestation(&id, &1, &signature),
        Err(Ok(NotSubmitted))
    );
    f.assert_funds(1, 243, 257, 0);
}

#[test]
fn invalid_signature_traps_without_events_or_state_changes() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    let before = api.get_milestone(&id, &0);
    let mut bad = f.signature(id, 0, 100, &f.hash(1)).to_array();
    bad[10] ^= 1;
    assert_eq!(
        api.try_release_with_attestation(&id, &0, &BytesN::from_array(&f.env, &bad)),
        Err(Err(InvokeError::Abort))
    );
    assert!(f.env.events().all().events().is_empty());
    assert_eq!(api.get_milestone(&id, &0), before);
    assert_eq!(api.get_escrow(&id).locked_in_milestones, 100);
    f.assert_funds(1, 100, 0, 0);
    assert_eq!(
        api.release_with_attestation(&id, &0, &f.signature(id, 0, 100, &f.hash(1))),
        100
    );
}

#[test]
fn attestations_bind_each_v1_field() {
    let f = Fixture::new();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    for signature in [
        f.signature(id + 1, 0, 100, &f.hash(1)),
        f.signature(id, 1, 100, &f.hash(1)),
        f.signature(id, 0, 99, &f.hash(1)),
        f.signature(id, 0, 100, &f.hash(2)),
    ] {
        assert_eq!(
            f.api().try_release_with_attestation(&id, &0, &signature),
            Err(Err(InvokeError::Abort))
        );
    }
    f.assert_funds(1, 100, 0, 0);
}

#[test]
fn optimistic_release_starts_exactly_when_disputes_close() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    f.env.ledger().set_sequence_number(START + WINDOW - 1);
    assert_eq!(
        api.try_claim_optimistic_release(&id, &0),
        Err(Ok(ChallengeWindowOpen))
    );
    f.env.ledger().set_sequence_number(START + WINDOW);
    assert_eq!(
        api.try_open_dispute(&id, &0, &f.hash(3)),
        Err(Ok(ChallengeWindowClosed))
    );
    assert_eq!(api.claim_optimistic_release(&id, &0), 100);
    f.assert_auth(&f.agent);
    f.assert_funds(1, 0, 100, 0);
}

#[test]
fn dispute_on_final_open_ledger_blocks_every_release_path() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    f.env.ledger().set_sequence_number(START + WINDOW - 1);
    api.open_dispute(&id, &0, &f.hash(7));
    f.assert_auth(&f.client);
    assert_eq!(
        api.try_open_dispute(&id, &0, &f.hash(8)),
        Err(Ok(NotSubmitted))
    );
    assert_eq!(api.get_milestone(&id, &0).reason_hash, f.hash(7));
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    assert_eq!(api.try_approve_and_release(&id, &0), Err(Ok(NotSubmitted)));
    assert_eq!(
        api.try_release_with_attestation(&id, &0, &f.signature(id, 0, 100, &f.hash(1))),
        Err(Ok(NotSubmitted))
    );
    assert_eq!(
        api.try_claim_optimistic_release(&id, &0),
        Err(Ok(NotSubmitted))
    );
    assert_eq!(api.try_claim_timeout_refund(&id), Err(Ok(NothingToRefund)));
    f.assert_funds(1, 100, 0, 0);
}

#[test]
fn release_is_final_even_while_other_slots_are_open() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 50, 2);
    f.submit(id, 0, 50);
    api.approve_and_release(&id, &0);
    assert_eq!(api.try_approve_and_release(&id, &0), Err(Ok(NotSubmitted)));
    assert_eq!(
        api.try_open_dispute(&id, &0, &f.hash(3)),
        Err(Ok(NotSubmitted))
    );
    assert_eq!(
        api.try_submit_deliverable(&id, &0, &50, &f.hash(1), &f.hash(2)),
        Err(Ok(MilestoneAlreadyExists))
    );
    f.assert_funds(1, 50, 50, 0);
}

#[test]
fn invalid_dispute_transitions_and_out_of_range_splits_are_rejected() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    assert_eq!(api.try_resolve_dispute(&id, &0, &60), Err(Ok(NotDisputed)));
    api.open_dispute(&id, &0, &f.hash(3));
    for payout in [-1, 101] {
        assert_eq!(
            api.try_resolve_dispute(&id, &0, &payout),
            Err(Ok(InvalidPayout))
        );
    }
    assert_eq!(api.get_milestone(&id, &0).status, MilestoneStatus::Disputed);
    f.assert_funds(1, 100, 0, 0);
}

fn assert_split(payout: i128) {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    api.open_dispute(&id, &0, &f.hash(5));
    api.resolve_dispute(&id, &0, &payout);
    f.assert_auth(&f.arbiter);
    let m = api.get_milestone(&id, &0);
    assert_eq!(m.status, MilestoneStatus::Resolved);
    assert_eq!(m.reason_hash, f.hash(5));
    assert_eq!((m.agent_payout, m.client_refund), (payout, 100 - payout));
    assert_eq!(m.agent_payout + m.client_refund, m.amount);
    let e = api.get_escrow(&id);
    assert_eq!(
        (e.released_amount, e.refunded_amount),
        (payout, 100 - payout)
    );
    assert_eq!(
        (e.status, e.locked_in_milestones, e.settled_milestones),
        (EscrowStatus::Completed, 0, 1)
    );
    assert_eq!(
        api.try_resolve_dispute(&id, &0, &payout),
        Err(Ok(NotDisputed))
    );
    f.assert_funds(1, 0, payout, 100 - payout);
}

#[test]
fn arbiter_full_refund() {
    assert_split(0);
}

#[test]
fn arbiter_sixty_percent_payout() {
    assert_split(60);
}

#[test]
fn arbiter_full_payout() {
    assert_split(100);
}

#[test]
fn timeout_requires_strictly_past_deadline_and_expires_idle_escrow() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.env.ledger().set_sequence_number(DEADLINE);
    assert_eq!(
        api.try_claim_timeout_refund(&id),
        Err(Ok(DeadlineNotPassed))
    );
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    assert_eq!(
        api.try_submit_deliverable(&id, &0, &50, &f.hash(1), &f.hash(2)),
        Err(Ok(DeadlinePassed))
    );
    assert_eq!(api.claim_timeout_refund(&id), 100);
    f.assert_auth(&f.client);
    assert_eq!(api.get_escrow(&id).status, EscrowStatus::Expired);
    assert_eq!(api.try_claim_timeout_refund(&id), Err(Ok(NothingToRefund)));
    f.assert_funds(1, 0, 0, 100);
}

#[test]
fn timeout_preserves_disputed_and_submitted_funds_until_settlement() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(200, 100, 3);
    f.submit(id, 0, 50);
    api.approve_and_release(&id, &0);
    f.env.ledger().set_sequence_number(DEADLINE);
    f.submit(id, 1, 80);
    f.submit(id, 2, 40);
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    api.open_dispute(&id, &1, &f.hash(3));
    assert_eq!(api.claim_timeout_refund(&id), 30);
    assert_eq!(api.try_claim_timeout_refund(&id), Err(Ok(NothingToRefund)));
    let e = api.get_escrow(&id);
    assert_eq!(
        (e.status, e.locked_in_milestones, e.refunded_amount),
        (EscrowStatus::Active, 120, 30)
    );
    f.assert_funds(1, 120, 50, 30);
    api.resolve_dispute(&id, &1, &48);
    f.assert_funds(1, 40, 98, 62);
    f.env.ledger().set_sequence_number(DEADLINE + WINDOW);
    assert_eq!(api.claim_optimistic_release(&id, &2), 40);
    assert_eq!(api.get_escrow(&id).status, EscrowStatus::Completed);
    f.assert_funds(1, 0, 138, 62);
}

#[test]
fn last_settlement_returns_unspent_budget_without_changing_milestone_payout() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 70, 2);
    f.submit(id, 1, 20);
    api.approve_and_release(&id, &1);
    f.assert_funds(1, 80, 20, 0);
    f.submit(id, 0, 50);
    assert_eq!(api.approve_and_release(&id, &0), 50);
    assert_eq!(
        f.env.events().all().filter_by_contract(&f.contract),
        [MilestoneReleased {
            escrow_id: id,
            milestone_idx: 0,
            amount: 50,
            unused_refund: 30
        }
        .to_xdr(&f.env, &f.contract)]
    );
    let e = api.get_escrow(&id);
    assert_eq!(
        (e.status, e.settled_milestones, e.refunded_amount),
        (EscrowStatus::Completed, 2, 30)
    );
    assert_eq!(api.get_milestone(&id, &0).client_refund, 0);
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    assert_eq!(api.try_claim_timeout_refund(&id), Err(Ok(NothingToRefund)));
    f.assert_funds(1, 0, 70, 30);
}

#[test]
fn final_dispute_separates_unused_budget_from_split() {
    let f = Fixture::new();
    let api = f.api();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 60);
    api.open_dispute(&id, &0, &f.hash(3));
    api.resolve_dispute(&id, &0, &36);
    assert_eq!(
        f.env.events().all().filter_by_contract(&f.contract),
        [DisputeResolved {
            escrow_id: id,
            milestone_idx: 0,
            agent_payout: 36,
            client_refund: 24,
            unused_refund: 40
        }
        .to_xdr(&f.env, &f.contract)]
    );
    assert_eq!(api.get_milestone(&id, &0).client_refund, 24);
    assert_eq!(api.get_escrow(&id).refunded_amount, 64);
    assert_eq!(api.get_escrow(&id).status, EscrowStatus::Completed);
    f.assert_funds(1, 0, 36, 64);
}

#[test]
fn stats_reconcile_across_completed_active_and_expired_escrows() {
    let f = Fixture::new();
    let api = f.api();
    let one = f.create(100, 100, 1);
    let two = f.create(200, 100, 2);
    let three = f.create(300, 300, 1);
    f.submit(one, 0, 90);
    api.approve_and_release(&one, &0);
    f.submit(two, 0, 100);
    api.open_dispute(&two, &0, &f.hash(3));
    api.resolve_dispute(&two, &0, &60);
    f.submit(two, 1, 75);
    f.env.ledger().set_sequence_number(DEADLINE + 1);
    api.claim_timeout_refund(&three);
    f.assert_funds(3, 100, 150, 350);
    let recent = api.list_recent_escrows(&10);
    assert_eq!(recent.len(), 3);
    assert_eq!(recent.get(0), Some(api.get_escrow(&three)));
    assert_eq!(recent.get(1), Some(api.get_escrow(&two)));
    assert_eq!(recent.get(2), Some(api.get_escrow(&one)));
}

#[test]
fn recent_escrows_are_newest_first_and_bounded() {
    let f = Fixture::new();
    let api = f.api();
    for i in 1..=22 {
        assert_eq!(f.create(10, 10, 1), i);
    }
    assert!(api.list_recent_escrows(&0).is_empty());
    assert_eq!(api.list_recent_escrows(&1).len(), 1);
    let recent = api.list_recent_escrows(&u32::MAX);
    assert_eq!(recent.len(), 20);
    for (i, record) in recent.iter().enumerate() {
        assert_eq!(record.escrow_id, 22 - i as u64);
    }
    f.assert_funds(22, 220, 0, 0);
}

#[test]
fn writes_extend_instance_and_both_persistent_entries() {
    use storage::DataKey;
    let f = Fixture::new();
    let id = f.create(100, 100, 1);
    f.submit(id, 0, 100);
    f.env.as_contract(&f.contract, || {
        let store = f.env.storage();
        assert!(store.instance().get_ttl() >= 518_400);
        assert!(store.persistent().get_ttl(&DataKey::Escrow(id)) >= 518_400);
        assert!(store.persistent().get_ttl(&DataKey::Milestone(id, 0)) >= 518_400);
    });
}
