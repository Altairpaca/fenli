use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};

macro_rules! str_enum {
    ($name:ident { $($variant:ident => $lit:literal),+ $(,)? }) => {
        impl $name {
            pub fn as_str(&self) -> &'static str {
                match self { $(Self::$variant => $lit),+ }
            }
            pub fn parse(value: &str) -> CoreResult<Self> {
                match value {
                    $($lit => Ok(Self::$variant),)+
                    other => Err(CoreError::InvalidArgument(format!(
                        "unknown {}: {}", stringify!($name), other
                    ))),
                }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Asset,
    Liability,
    Equity,
}

str_enum!(AccountKind { Asset => "asset", Liability => "liability", Equity => "equity" });

impl AccountKind {
    /// Sign in which this kind normally carries a positive balance.
    pub fn is_asset_like(&self) -> bool {
        matches!(self, Self::Asset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSubtype {
    Cash,
    DebitCard,
    CreditCard,
    EWallet,
    Receivable,
    Payable,
    Investment,
    Other,
}

str_enum!(AccountSubtype {
    Cash => "cash",
    DebitCard => "debit_card",
    CreditCard => "credit_card",
    EWallet => "e_wallet",
    Receivable => "receivable",
    Payable => "payable",
    Investment => "investment",
    Other => "other",
});

impl AccountSubtype {
    pub fn default_kind(&self) -> AccountKind {
        match self {
            Self::CreditCard | Self::Payable => AccountKind::Liability,
            Self::Receivable
            | Self::Cash
            | Self::DebitCard
            | Self::EWallet
            | Self::Investment
            | Self::Other => AccountKind::Asset,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub ledger_id: Uuid,
    pub name: String,
    pub kind: AccountKind,
    pub subtype: AccountSubtype,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub is_system: bool,
    pub system_key: Option<String>,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryKind {
    Income,
    Expense,
}

str_enum!(CategoryKind { Income => "income", Expense => "expense" });

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub ledger_id: Uuid,
    pub name: String,
    pub kind: CategoryKind,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub is_system: bool,
    pub system_key: Option<String>,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionKind {
    Expense,
    Income,
    Transfer,
    Refund,
    Adjustment,
    LoanLend,
    LoanBorrow,
    LoanRepayment,
    ReimbursementClaim,
    ReimbursementPayout,
    ReimbursementReversal,
}

str_enum!(TransactionKind {
    Expense => "expense",
    Income => "income",
    Transfer => "transfer",
    Refund => "refund",
    Adjustment => "adjustment",
    LoanLend => "loan_lend",
    LoanBorrow => "loan_borrow",
    LoanRepayment => "loan_repayment",
    ReimbursementClaim => "reimbursement_claim",
    ReimbursementPayout => "reimbursement_payout",
    ReimbursementReversal => "reimbursement_reversal",
});

impl TransactionKind {
    /// Kinds created by dedicated loan/reimbursement workflows. They cannot be
    /// edited or voided through the generic transaction endpoints.
    pub fn is_system_linked(&self) -> bool {
        matches!(
            self,
            Self::LoanLend
                | Self::LoanBorrow
                | Self::LoanRepayment
                | Self::ReimbursementClaim
                | Self::ReimbursementPayout
                | Self::ReimbursementReversal
        )
    }

    pub fn is_simple(&self) -> bool {
        matches!(
            self,
            Self::Expense | Self::Income | Self::Transfer | Self::Refund | Self::Adjustment
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub ledger_id: Uuid,
    pub kind: TransactionKind,
    pub occurred_on: NaiveDate,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub source: String,
    pub external_id: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
    pub loan_id: Option<Uuid>,
    pub reimbursement_id: Option<Uuid>,
}

impl Transaction {
    pub fn is_voided(&self) -> bool {
        self.voided_at.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Posting {
    pub id: Uuid,
    pub transaction_id: Uuid,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub amount_minor: i64,
    pub currency: String,
    pub memo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub id: Uuid,
    pub name: String,
    pub base_currency: String,
    pub timezone: String,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub id: Uuid,
    pub ledger_id: Uuid,
    /// Calendar month in YYYY-MM format.
    pub month: String,
    /// None means the whole-month total budget; Some(category) is a category budget.
    pub category_id: Option<Uuid>,
    pub amount_minor: i64,
    pub currency: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Editor,
    Approver,
    Viewer,
    Auditor,
}

str_enum!(Role {
    Owner => "owner",
    Admin => "admin",
    Editor => "editor",
    Approver => "approver",
    Viewer => "viewer",
    Auditor => "auditor",
});

impl Role {
    pub fn can_view(&self) -> bool {
        true
    }

    /// Create/edit accounts, categories, transactions, budgets and loans.
    pub fn can_edit(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Editor)
    }

    pub fn can_manage_ledger(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_manage_members(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_assign_role(&self, target_role: Role) -> bool {
        match self {
            Self::Owner => true,
            Self::Admin => !matches!(target_role, Self::Owner | Self::Admin),
            _ => false,
        }
    }

    pub fn can_approve(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Approver)
    }

    pub fn can_audit(&self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Auditor)
    }

    pub fn can_transfer_ownership(&self) -> bool {
        matches!(self, Self::Owner)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoanDirection {
    /// The ledger owner lent money to someone (money leaves the funds account).
    Lending,
    /// The ledger owner borrowed money from someone (money enters the funds account).
    Borrowing,
}

str_enum!(LoanDirection { Lending => "lending", Borrowing => "borrowing" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoanStatus {
    Active,
    Settled,
    WrittenOff,
}

str_enum!(LoanStatus { Active => "active", Settled => "settled", WrittenOff => "written_off" });

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Loan {
    pub id: Uuid,
    pub ledger_id: Uuid,
    pub direction: LoanDirection,
    pub counterparty: String,
    pub principal_minor: i64,
    pub currency: String,
    pub account_id: Uuid,
    pub system_account_id: Uuid,
    /// Annual interest rate in basis points (100 = 1%).
    pub interest_rate_bps: i32,
    pub start_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub note: Option<String>,
    pub status: LoanStatus,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanRepayment {
    pub id: Uuid,
    pub loan_id: Uuid,
    pub ledger_id: Uuid,
    pub account_id: Uuid,
    pub principal_minor: i64,
    pub interest_minor: i64,
    pub occurred_on: NaiveDate,
    pub note: Option<String>,
    pub transaction_id: Uuid,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

impl Loan {
    pub fn outstanding_principal(&self, repayments: &[LoanRepayment]) -> i64 {
        let repaid: i64 = repayments
            .iter()
            .filter(|r| r.loan_id == self.id)
            .map(|r| r.principal_minor)
            .sum();
        (self.principal_minor - repaid).max(0)
    }

    pub fn is_overdue(&self, repayments: &[LoanRepayment], today: NaiveDate) -> bool {
        self.status == LoanStatus::Active
            && self.outstanding_principal(repayments) > 0
            && self.due_date.is_some_and(|d| d < today)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReimbursementStatus {
    Pending,
    Approved,
    PartiallyPaid,
    Paid,
    Rejected,
    Cancelled,
}

str_enum!(ReimbursementStatus {
    Pending => "pending",
    Approved => "approved",
    PartiallyPaid => "partially_paid",
    Paid => "paid",
    Rejected => "rejected",
    Cancelled => "cancelled",
});

impl ReimbursementStatus {
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Pending | Self::Approved | Self::PartiallyPaid)
    }
    pub fn occupies_claim(&self) -> bool {
        matches!(
            self,
            Self::Pending | Self::Approved | Self::PartiallyPaid | Self::Paid
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reimbursement {
    pub id: Uuid,
    pub ledger_id: Uuid,
    pub title: String,
    pub status: ReimbursementStatus,
    pub total_minor: i64,
    pub currency: String,
    pub note: Option<String>,
    pub claim_transaction_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReimbursementItem {
    pub id: Uuid,
    pub reimbursement_id: Uuid,
    pub transaction_id: Uuid,
    pub category_id: Uuid,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReimbursementPayout {
    pub id: Uuid,
    pub reimbursement_id: Uuid,
    pub account_id: Uuid,
    pub amount_minor: i64,
    pub occurred_on: NaiveDate,
    pub note: Option<String>,
    pub transaction_id: Uuid,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

/// System keys used for auto-created accounts/categories.
pub mod system_keys {
    pub const LOAN_RECEIVABLE: &str = "loan_receivable";
    pub const LOAN_PAYABLE: &str = "loan_payable";
    pub const REIMBURSEMENT_RECEIVABLE: &str = "reimbursement_receivable";
    pub const INTEREST_INCOME: &str = "interest_income";
    pub const INTEREST_EXPENSE: &str = "interest_expense";
}

/// Default categories seeded into every new ledger.
pub fn default_categories() -> Vec<(&'static str, CategoryKind)> {
    vec![
        ("餐饮", CategoryKind::Expense),
        ("交通", CategoryKind::Expense),
        ("购物", CategoryKind::Expense),
        ("居住", CategoryKind::Expense),
        ("娱乐", CategoryKind::Expense),
        ("医疗", CategoryKind::Expense),
        ("学习", CategoryKind::Expense),
        ("人情", CategoryKind::Expense),
        ("其他", CategoryKind::Expense),
        ("工资", CategoryKind::Income),
        ("奖金", CategoryKind::Income),
        ("兼职", CategoryKind::Income),
        ("投资收益", CategoryKind::Income),
        ("红包", CategoryKind::Income),
        ("其他收入", CategoryKind::Income),
    ]
}
