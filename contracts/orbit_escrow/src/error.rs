use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum EscrowError {
    EscrowNotFound = 1,
    MilestoneNotFound = 2,
    InvalidBudget = 3,
    InvalidCap = 4,
    InvalidMilestoneCount = 5,
    InsufficientCapacity = 6,
    InvalidDeadline = 7,
    InvalidParties = 8,
    EscrowNotActive = 9,
    DeadlinePassed = 10,
    InvalidMilestoneIndex = 11,
    MilestoneAlreadyExists = 12,
    InvalidAmount = 13,
    CapExceeded = 14,
    InsufficientBudget = 15,
    NotSubmitted = 16,
    ChallengeWindowOpen = 17,
    ChallengeWindowClosed = 18,
    NotDisputed = 19,
    InvalidPayout = 20,
    DeadlineNotPassed = 21,
    NothingToRefund = 22,
    ArithmeticOverflow = 23,
}
