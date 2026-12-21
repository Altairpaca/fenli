//! Heliya core: double-entry ledger primitives, validation and reporting.
//! All money is stored as integer minor units; this crate never uses floating point.

pub mod error;
pub mod model;
pub mod money;
pub mod posting;
pub mod reports;

pub use error::{CoreError, CoreResult};
pub use model::*;
pub use money::{format_minor, parse_decimal_to_minor};
pub use posting::{
    adjustment_postings, expense_postings, income_postings, loan_borrow_postings,
    loan_lend_postings, loan_repayment_postings, refund_postings, reimbursement_claim_postings,
    reimbursement_payout_postings, reimbursement_reversal_postings, transfer_postings,
    validate_postings, validate_postings_against, PostingDraft,
};
pub use reports::{
    account_balances, budget_spent, net_worth, summarize, AccountBalance, CategorySummary,
    LedgerSummary, MonthSummary, NetWorth,
};
