use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{
    Account, AccountKind, AccountSubtype, Category, CategoryKind, Posting, Transaction,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySummary {
    pub category_id: Uuid,
    pub name: String,
    pub kind: CategoryKind,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthSummary {
    pub month: String,
    pub income_minor: i64,
    pub expense_minor: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LedgerSummary {
    pub income_minor: i64,
    pub expense_minor: i64,
    pub net_minor: i64,
    pub by_category: Vec<CategorySummary>,
    pub monthly: Vec<MonthSummary>,
}

/// Compute income/expense summary from category postings.
/// Expense category postings with positive amounts increase spending; refunds/reimbursement
/// claims carry negative amounts and reduce spending. Income postings are credits (negative)
/// and are reported as positive income.
pub fn summarize(
    transactions: &[Transaction],
    postings: &[Posting],
    categories: &[Category],
    from: NaiveDate,
    to: NaiveDate,
    base_currency: &str,
) -> LedgerSummary {
    let txn_map: HashMap<Uuid, &Transaction> = transactions
        .iter()
        .filter(|t| !t.is_voided() && t.occurred_on >= from && t.occurred_on <= to)
        .map(|t| (t.id, t))
        .collect();
    let cat_map: HashMap<Uuid, &Category> = categories.iter().map(|c| (c.id, c)).collect();
    let mut by_cat: HashMap<Uuid, i64> = HashMap::new();
    let mut months: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    let mut income = 0i64;
    let mut expense = 0i64;

    for p in postings {
        if p.currency != base_currency {
            continue;
        }
        let Some(cat_id) = p.category_id else {
            continue;
        };
        let Some(txn) = txn_map.get(&p.transaction_id) else {
            continue;
        };
        let Some(cat) = cat_map.get(&cat_id) else {
            continue;
        };
        let month = txn.occurred_on.format("%Y-%m").to_string();
        let entry = months.entry(month).or_insert((0, 0));
        match cat.kind {
            CategoryKind::Expense => {
                expense = expense.saturating_add(p.amount_minor);
                *by_cat.entry(cat.id).or_insert(0) += p.amount_minor;
                entry.1 = entry.1.saturating_add(p.amount_minor);
            }
            CategoryKind::Income => {
                let value = -p.amount_minor;
                income = income.saturating_add(value);
                *by_cat.entry(cat.id).or_insert(0) += value;
                entry.0 = entry.0.saturating_add(value);
            }
        }
    }

    let mut by_category: Vec<CategorySummary> = by_cat
        .into_iter()
        .filter_map(|(id, amount)| {
            cat_map.get(&id).map(|c| CategorySummary {
                category_id: id,
                name: c.name.clone(),
                kind: c.kind,
                amount_minor: amount,
            })
        })
        .collect();
    by_category.sort_by(|a, b| {
        b.amount_minor
            .cmp(&a.amount_minor)
            .then_with(|| a.name.cmp(&b.name))
    });

    let monthly = months
        .into_iter()
        .map(|(month, (income_minor, expense_minor))| MonthSummary {
            month,
            income_minor,
            expense_minor,
        })
        .collect();

    LedgerSummary {
        income_minor: income,
        expense_minor: expense,
        net_minor: income - expense,
        by_category,
        monthly,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalance {
    pub account_id: Uuid,
    pub name: String,
    pub kind: AccountKind,
    pub subtype: AccountSubtype,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub balance_minor: i64,
    pub is_system: bool,
    pub archived: bool,
}

/// Compute signed balances for all accounts: opening balance + all non-voided account postings.
/// Asset balances are normally positive, liability balances negative (amount owed).
pub fn account_balances(
    accounts: &[Account],
    transactions: &[Transaction],
    postings: &[Posting],
) -> Vec<AccountBalance> {
    let valid_txns: std::collections::HashSet<Uuid> = transactions
        .iter()
        .filter(|t| !t.is_voided())
        .map(|t| t.id)
        .collect();
    let mut sums: HashMap<Uuid, i64> = HashMap::new();
    for p in postings {
        let Some(acct_id) = p.account_id else {
            continue;
        };
        if !valid_txns.contains(&p.transaction_id) {
            continue;
        }
        *sums.entry(acct_id).or_insert(0) += p.amount_minor;
    }
    let mut out: Vec<AccountBalance> = accounts
        .iter()
        .map(|a| {
            let posted = sums.get(&a.id).copied().unwrap_or(0);
            AccountBalance {
                account_id: a.id,
                name: a.name.clone(),
                kind: a.kind,
                subtype: a.subtype,
                currency: a.currency.clone(),
                opening_balance_minor: a.opening_balance_minor,
                balance_minor: a.opening_balance_minor.saturating_add(posted),
                is_system: a.is_system,
                archived: a.archived,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        let rank = |k: AccountKind| match k {
            AccountKind::Asset => 0,
            AccountKind::Liability => 1,
            AccountKind::Equity => 2,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetWorth {
    pub assets_minor: i64,
    /// Positive number representing what is owed on liability accounts.
    pub liabilities_minor: i64,
    pub net_minor: i64,
    pub currency: String,
}

pub fn net_worth(
    accounts: &[Account],
    balances: &[AccountBalance],
    base_currency: &str,
) -> NetWorth {
    let mut assets = 0i64;
    let mut liabilities_signed = 0i64;
    for a in accounts {
        if a.currency != base_currency || a.archived {
            continue;
        }
        let Some(b) = balances.iter().find(|b| b.account_id == a.id) else {
            continue;
        };
        match a.kind {
            AccountKind::Asset => assets = assets.saturating_add(b.balance_minor),
            AccountKind::Liability => {
                liabilities_signed = liabilities_signed.saturating_add(b.balance_minor)
            }
            AccountKind::Equity => {}
        }
    }
    NetWorth {
        assets_minor: assets,
        liabilities_minor: -liabilities_signed,
        net_minor: assets.saturating_add(liabilities_signed),
        currency: base_currency.to_string(),
    }
}

pub fn budget_spent(summary: &LedgerSummary, category_id: Option<Uuid>) -> i64 {
    match category_id {
        None => summary.expense_minor,
        Some(id) => summary
            .by_category
            .iter()
            .find(|c| c.category_id == id && c.kind == CategoryKind::Expense)
            .map(|c| c.amount_minor)
            .unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{system_keys, TransactionKind};
    use crate::posting::*;
    use chrono::{TimeZone, Utc};

    fn uid() -> Uuid {
        Uuid::now_v7()
    }
    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    struct Fixture {
        accounts: Vec<Account>,
        categories: Vec<Category>,
        txns: Vec<Transaction>,
        postings: Vec<Posting>,
        cash: Uuid,
        bank: Uuid,
        food: Uuid,
        salary: Uuid,
        receivable: Uuid,
        payable: Uuid,
        interest_income: Uuid,
        interest_expense: Uuid,
    }

    impl Fixture {
        fn new() -> Self {
            let ledger_id = uid();
            let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
            let mk_acct = |name: &str,
                           kind: AccountKind,
                           subtype: AccountSubtype,
                           sys: Option<&str>| Account {
                id: uid(),
                ledger_id,
                name: name.into(),
                kind,
                subtype,
                currency: "CNY".into(),
                opening_balance_minor: 0,
                is_system: sys.is_some(),
                system_key: sys.map(str::to_string),
                archived: false,
                created_at: now,
                updated_at: now,
            };
            let cash = mk_acct("现金", AccountKind::Asset, AccountSubtype::Cash, None);
            let bank = mk_acct(
                "银行卡",
                AccountKind::Asset,
                AccountSubtype::DebitCard,
                None,
            );
            let receivable = mk_acct(
                "应收借出款",
                AccountKind::Asset,
                AccountSubtype::Receivable,
                Some(system_keys::LOAN_RECEIVABLE),
            );
            let payable = mk_acct(
                "应付借入款",
                AccountKind::Liability,
                AccountSubtype::Payable,
                Some(system_keys::LOAN_PAYABLE),
            );
            let mk_cat = |name: &str, kind: CategoryKind, sys: Option<&str>| Category {
                id: uid(),
                ledger_id,
                name: name.into(),
                kind,
                parent_id: None,
                icon: None,
                color: None,
                sort_order: 0,
                is_system: sys.is_some(),
                system_key: sys.map(str::to_string),
                archived: false,
                created_at: now,
                updated_at: now,
            };
            let food = mk_cat("餐饮", CategoryKind::Expense, None);
            let salary = mk_cat("工资", CategoryKind::Income, None);
            let interest_income = mk_cat(
                "利息收入",
                CategoryKind::Income,
                Some(system_keys::INTEREST_INCOME),
            );
            let interest_expense = mk_cat(
                "利息支出",
                CategoryKind::Expense,
                Some(system_keys::INTEREST_EXPENSE),
            );
            Self {
                accounts: vec![
                    cash.clone(),
                    bank.clone(),
                    receivable.clone(),
                    payable.clone(),
                ],
                categories: vec![
                    food.clone(),
                    salary.clone(),
                    interest_income.clone(),
                    interest_expense.clone(),
                ],
                txns: vec![],
                postings: vec![],
                cash: cash.id,
                bank: bank.id,
                food: food.id,
                salary: salary.id,
                receivable: receivable.id,
                payable: payable.id,
                interest_income: interest_income.id,
                interest_expense: interest_expense.id,
            }
        }

        fn add(
            &mut self,
            kind: TransactionKind,
            occurred_on: NaiveDate,
            drafts: Vec<PostingDraft>,
        ) -> Uuid {
            let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
            let txn_id = uid();
            self.txns.push(Transaction {
                id: txn_id,
                ledger_id: self.accounts[0].ledger_id,
                kind,
                occurred_on,
                payee: None,
                note: None,
                source: "test".into(),
                external_id: None,
                created_by: None,
                created_at: now,
                updated_at: now,
                voided_at: None,
                loan_id: None,
                reimbursement_id: None,
            });
            for d in drafts {
                self.postings.push(Posting {
                    id: uid(),
                    transaction_id: txn_id,
                    account_id: d.account_id,
                    category_id: d.category_id,
                    amount_minor: d.amount_minor,
                    currency: d.currency,
                    memo: d.memo,
                });
            }
            txn_id
        }
    }

    #[test]
    fn reports_expense_income_transfer_refund_and_balances() {
        let mut f = Fixture::new();
        f.add(
            TransactionKind::Expense,
            date(1),
            expense_postings(f.cash, f.food, 1000, "CNY").unwrap(),
        );
        f.add(
            TransactionKind::Refund,
            date(2),
            refund_postings(f.cash, f.food, 200, "CNY").unwrap(),
        );
        f.add(
            TransactionKind::Income,
            date(3),
            income_postings(f.cash, f.salary, 5000, "CNY").unwrap(),
        );
        f.add(
            TransactionKind::Transfer,
            date(4),
            transfer_postings(f.cash, f.bank, 3000, "CNY").unwrap(),
        );
        let s = summarize(
            &f.txns,
            &f.postings,
            &f.categories,
            date(1),
            date(31),
            "CNY",
        );
        assert_eq!(s.income_minor, 5000);
        assert_eq!(s.expense_minor, 800);
        assert_eq!(s.net_minor, 4200);
        let food = s
            .by_category
            .iter()
            .find(|c| c.category_id == f.food)
            .unwrap();
        assert_eq!(food.amount_minor, 800);
        let balances = account_balances(&f.accounts, &f.txns, &f.postings);
        let cash = balances.iter().find(|b| b.account_id == f.cash).unwrap();
        assert_eq!(cash.balance_minor, 5000 - 1000 + 200 - 3000);
        let bank = balances.iter().find(|b| b.account_id == f.bank).unwrap();
        assert_eq!(bank.balance_minor, 3000);
        let nw = net_worth(&f.accounts, &balances, "CNY");
        assert_eq!(nw.net_minor, 4200);
        assert_eq!(nw.liabilities_minor, 0);
    }

    #[test]
    fn loans_and_reimbursements_flow_through_reports() {
        let mut f = Fixture::new();
        // lend 1000
        f.add(
            TransactionKind::LoanLend,
            date(1),
            loan_lend_postings(f.bank, f.receivable, 1000, "CNY").unwrap(),
        );
        // repaid 600 principal + 50 interest
        f.add(
            TransactionKind::LoanRepayment,
            date(5),
            loan_repayment_postings(
                crate::model::LoanDirection::Lending,
                f.bank,
                f.receivable,
                f.interest_income,
                600,
                50,
                "CNY",
            )
            .unwrap(),
        );
        // borrow 500
        f.add(
            TransactionKind::LoanBorrow,
            date(6),
            loan_borrow_postings(f.bank, f.payable, 500, "CNY").unwrap(),
        );
        // repay 200 principal + 10 interest
        f.add(
            TransactionKind::LoanRepayment,
            date(7),
            loan_repayment_postings(
                crate::model::LoanDirection::Borrowing,
                f.bank,
                f.payable,
                f.interest_expense,
                200,
                10,
                "CNY",
            )
            .unwrap(),
        );
        // expense 300 then reimburse 300
        f.add(
            TransactionKind::Expense,
            date(8),
            expense_postings(f.cash, f.food, 300, "CNY").unwrap(),
        );
        f.add(
            TransactionKind::ReimbursementClaim,
            date(9),
            reimbursement_claim_postings(f.receivable, &[(f.food, 300)], "CNY").unwrap(),
        );
        f.add(
            TransactionKind::ReimbursementPayout,
            date(10),
            reimbursement_payout_postings(f.cash, f.receivable, 300, "CNY").unwrap(),
        );
        let s = summarize(
            &f.txns,
            &f.postings,
            &f.categories,
            date(1),
            date(31),
            "CNY",
        );
        assert_eq!(s.income_minor, 50);
        assert_eq!(s.expense_minor, 10 + 300 - 300);
        let balances = account_balances(&f.accounts, &f.txns, &f.postings);
        let bank = balances.iter().find(|b| b.account_id == f.bank).unwrap();
        assert_eq!(bank.balance_minor, -1000 + 650 + 500 - 210);
        let recv = balances
            .iter()
            .find(|b| b.account_id == f.receivable)
            .unwrap();
        assert_eq!(recv.balance_minor, 1000 - 600 - 300 + 300);
        let payable = balances.iter().find(|b| b.account_id == f.payable).unwrap();
        assert_eq!(payable.balance_minor, -500 + 200);
        let nw = net_worth(&f.accounts, &balances, "CNY");
        // cash 0, bank -60, receivable 400, payable -300 => assets 340, liabilities 300, net 40;
        // income 50 - expense 10 = 40.
        assert_eq!(nw.assets_minor, 340);
        assert_eq!(nw.liabilities_minor, 300);
        assert_eq!(nw.net_minor, 40);
    }
}
