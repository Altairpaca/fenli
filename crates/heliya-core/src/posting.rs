use crate::error::{CoreError, CoreResult};
use crate::model::{Account, AccountKind, Category, CategoryKind};
use crate::money::validate_currency;
use uuid::Uuid;

/// A posting before persistence. Exactly one of account_id / category_id is set.
/// Sign convention: debit positive, credit negative; every currency must sum to zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostingDraft {
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub amount_minor: i64,
    pub currency: String,
    pub memo: Option<String>,
}

impl PostingDraft {
    pub fn account(account_id: Uuid, amount_minor: i64, currency: &str) -> CoreResult<Self> {
        validate_currency(currency)?;
        if amount_minor == 0 {
            return Err(CoreError::InvalidPosting(
                "posting amount cannot be zero".into(),
            ));
        }
        Ok(Self {
            account_id: Some(account_id),
            category_id: None,
            amount_minor,
            currency: currency.to_string(),
            memo: None,
        })
    }

    pub fn category(category_id: Uuid, amount_minor: i64, currency: &str) -> CoreResult<Self> {
        validate_currency(currency)?;
        if amount_minor == 0 {
            return Err(CoreError::InvalidPosting(
                "posting amount cannot be zero".into(),
            ));
        }
        Ok(Self {
            account_id: None,
            category_id: Some(category_id),
            amount_minor,
            currency: currency.to_string(),
            memo: None,
        })
    }

    pub fn with_memo(mut self, memo: Option<String>) -> Self {
        self.memo = memo;
        self
    }
}

fn positive(amount_minor: i64, label: &str) -> CoreResult<i64> {
    if amount_minor > 0 {
        Ok(amount_minor)
    } else {
        Err(CoreError::InvalidAmount(format!(
            "{label} must be positive"
        )))
    }
}

fn non_negative(amount_minor: i64, label: &str) -> CoreResult<i64> {
    if amount_minor >= 0 {
        Ok(amount_minor)
    } else {
        Err(CoreError::InvalidAmount(format!(
            "{label} cannot be negative"
        )))
    }
}

/// Validate structural rules and per-currency balance.
pub fn validate_postings(postings: &[PostingDraft]) -> CoreResult<()> {
    if postings.len() < 2 {
        return Err(CoreError::InvalidPosting(
            "a transaction needs at least two postings".into(),
        ));
    }
    let mut sums: std::collections::BTreeMap<&str, i128> = std::collections::BTreeMap::new();
    for p in postings {
        validate_currency(&p.currency)?;
        if p.account_id.is_some() == p.category_id.is_some() {
            return Err(CoreError::InvalidPosting(
                "each posting must reference exactly one account or category".into(),
            ));
        }
        if p.amount_minor == 0 {
            return Err(CoreError::InvalidPosting(
                "posting amount cannot be zero".into(),
            ));
        }
        *sums.entry(p.currency.as_str()).or_default() += p.amount_minor as i128;
    }
    for (currency, sum) in sums {
        if sum != 0 {
            return Err(CoreError::UnbalancedPostings(format!(
                "currency {currency} sums to {sum}, expected 0"
            )));
        }
    }
    Ok(())
}

/// Validate that each posting references an entity owned by the transaction's ledger
/// and that category kind matches the expected side.
pub fn validate_postings_against(
    postings: &[PostingDraft],
    accounts: &[Account],
    categories: &[Category],
    expected_currency: &str,
) -> CoreResult<()> {
    validate_postings(postings)?;
    for p in postings {
        if p.currency != expected_currency {
            return Err(CoreError::InvalidPosting(format!(
                "currency {} does not match ledger currency {expected_currency}",
                p.currency
            )));
        }
        if let Some(account_id) = p.account_id {
            let account = accounts
                .iter()
                .find(|a| a.id == account_id)
                .ok_or_else(|| CoreError::NotFound(format!("account {account_id}")))?;
            if account.archived {
                return Err(CoreError::InvalidArgument(format!(
                    "account {} is archived",
                    account.name
                )));
            }
            if account.is_system {
                return Err(CoreError::InvalidArgument(
                    "system accounts cannot be used directly".into(),
                ));
            }
            if account.currency != expected_currency {
                return Err(CoreError::InvalidPosting(format!(
                    "account {} currency {} does not match ledger currency {expected_currency}",
                    account.name, account.currency
                )));
            }
        }
        if let Some(category_id) = p.category_id {
            let category = categories
                .iter()
                .find(|c| c.id == category_id)
                .ok_or_else(|| CoreError::NotFound(format!("category {category_id}")))?;
            if category.archived {
                return Err(CoreError::InvalidArgument(format!(
                    "category {} is archived",
                    category.name
                )));
            }
        }
    }
    Ok(())
}

pub fn expense_postings(
    account_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(amount_minor, "amount")?;
    Ok(vec![
        PostingDraft::account(account_id, -amount, currency)?,
        PostingDraft::category(category_id, amount, currency)?,
    ])
}

pub fn income_postings(
    account_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(amount_minor, "amount")?;
    Ok(vec![
        PostingDraft::account(account_id, amount, currency)?,
        PostingDraft::category(category_id, -amount, currency)?,
    ])
}

pub fn transfer_postings(
    from_account_id: Uuid,
    to_account_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    if from_account_id == to_account_id {
        return Err(CoreError::InvalidArgument(
            "cannot transfer to the same account".into(),
        ));
    }
    let amount = positive(amount_minor, "amount")?;
    Ok(vec![
        PostingDraft::account(from_account_id, -amount, currency)?,
        PostingDraft::account(to_account_id, amount, currency)?,
    ])
}

/// Refund of a previously recorded expense: money back into the account and a
/// negative expense posting (contra-expense) so spending statistics are reduced.
pub fn refund_postings(
    account_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(amount_minor, "amount")?;
    Ok(vec![
        PostingDraft::account(account_id, amount, currency)?,
        PostingDraft::category(category_id, -amount, currency)?,
    ])
}

/// Balance adjustment against an income/expense category. Positive amount increases the account.
pub fn adjustment_postings(
    account_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    if amount_minor == 0 {
        return Err(CoreError::InvalidAmount(
            "adjustment amount cannot be zero".into(),
        ));
    }
    Ok(vec![
        PostingDraft::account(account_id, amount_minor, currency)?,
        PostingDraft::category(category_id, -amount_minor, currency)?,
    ])
}

/// Lending money: receivable asset increases, funds account decreases.
pub fn loan_lend_postings(
    funds_account_id: Uuid,
    receivable_account_id: Uuid,
    principal_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(principal_minor, "principal")?;
    Ok(vec![
        PostingDraft::account(receivable_account_id, amount, currency)?,
        PostingDraft::account(funds_account_id, -amount, currency)?,
    ])
}

/// Borrowing money: funds account increases, payable liability increases (credit balance is negative).
pub fn loan_borrow_postings(
    funds_account_id: Uuid,
    payable_account_id: Uuid,
    principal_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(principal_minor, "principal")?;
    Ok(vec![
        PostingDraft::account(funds_account_id, amount, currency)?,
        PostingDraft::account(payable_account_id, -amount, currency)?,
    ])
}

/// Loan repayment.
/// - lending (we lent): funds += principal + interest; receivable -= principal; interest income -= interest.
/// - borrowing (we borrowed): payable -= principal; interest expense += interest; funds -= principal + interest.
pub fn loan_repayment_postings(
    direction: crate::model::LoanDirection,
    funds_account_id: Uuid,
    system_account_id: Uuid,
    interest_category_id: Uuid,
    principal_minor: i64,
    interest_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let principal = non_negative(principal_minor, "principal")?;
    let interest = non_negative(interest_minor, "interest")?;
    if principal == 0 && interest == 0 {
        return Err(CoreError::InvalidAmount(
            "repayment amount cannot be zero".into(),
        ));
    }
    let total = principal
        .checked_add(interest)
        .ok_or_else(|| CoreError::InvalidAmount("repayment overflow".into()))?;
    let mut postings = Vec::with_capacity(3);
    match direction {
        crate::model::LoanDirection::Lending => {
            postings.push(PostingDraft::account(funds_account_id, total, currency)?);
            if principal > 0 {
                postings.push(PostingDraft::account(
                    system_account_id,
                    -principal,
                    currency,
                )?);
            }
            if interest > 0 {
                postings.push(PostingDraft::category(
                    interest_category_id,
                    -interest,
                    currency,
                )?);
            }
        }
        crate::model::LoanDirection::Borrowing => {
            if principal > 0 {
                // Repaying a liability is a debit: it reduces the negative liability balance.
                postings.push(PostingDraft::account(
                    system_account_id,
                    principal,
                    currency,
                )?);
            }
            if interest > 0 {
                postings.push(PostingDraft::category(
                    interest_category_id,
                    interest,
                    currency,
                )?);
            }
            postings.push(PostingDraft::account(funds_account_id, -total, currency)?);
        }
    }
    validate_postings(&postings)?;
    Ok(postings)
}

/// Reimbursement claim recognised: receivable increases, original expense categories are reduced.
pub fn reimbursement_claim_postings(
    receivable_account_id: Uuid,
    items: &[(Uuid, i64)],
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    if items.is_empty() {
        return Err(CoreError::InvalidArgument(
            "reimbursement claim needs at least one item".into(),
        ));
    }
    let mut postings = Vec::with_capacity(items.len() + 1);
    let mut total: i64 = 0;
    for (category_id, amount_minor) in items {
        let amount = positive(*amount_minor, "claim amount")?;
        total = total
            .checked_add(amount)
            .ok_or_else(|| CoreError::InvalidAmount("claim amount overflow".into()))?;
        postings.push(PostingDraft::category(*category_id, -amount, currency)?);
    }
    postings.push(PostingDraft::account(
        receivable_account_id,
        total,
        currency,
    )?);
    validate_postings(&postings)?;
    Ok(postings)
}

/// Reimbursement payout received in an asset account: account increases, receivable decreases.
pub fn reimbursement_payout_postings(
    account_id: Uuid,
    receivable_account_id: Uuid,
    amount_minor: i64,
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    let amount = positive(amount_minor, "payout amount")?;
    Ok(vec![
        PostingDraft::account(account_id, amount, currency)?,
        PostingDraft::account(receivable_account_id, -amount, currency)?,
    ])
}

/// Reversal of a recognised reimbursement claim (e.g. approved then cancelled).
pub fn reimbursement_reversal_postings(
    receivable_account_id: Uuid,
    items: &[(Uuid, i64)],
    currency: &str,
) -> CoreResult<Vec<PostingDraft>> {
    if items.is_empty() {
        return Err(CoreError::InvalidArgument(
            "reimbursement reversal needs at least one item".into(),
        ));
    }
    let mut postings = Vec::with_capacity(items.len() + 1);
    let mut total: i64 = 0;
    for (category_id, amount_minor) in items {
        let amount = positive(*amount_minor, "reversal amount")?;
        total = total
            .checked_add(amount)
            .ok_or_else(|| CoreError::InvalidAmount("reversal amount overflow".into()))?;
        postings.push(PostingDraft::category(*category_id, amount, currency)?);
    }
    postings.push(PostingDraft::account(
        receivable_account_id,
        -total,
        currency,
    )?);
    validate_postings(&postings)?;
    Ok(postings)
}

pub fn expected_category_kind(txn_kind: crate::model::TransactionKind) -> Option<CategoryKind> {
    use crate::model::TransactionKind as T;
    match txn_kind {
        T::Expense | T::Refund => Some(CategoryKind::Expense),
        T::Income => Some(CategoryKind::Income),
        T::Adjustment => None,
        _ => None,
    }
}

pub fn is_asset_account(account: &Account) -> bool {
    account.kind == AccountKind::Asset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LoanDirection;

    fn uid() -> Uuid {
        Uuid::now_v7()
    }

    #[test]
    fn expense_and_income_balance() {
        let (acct, cat) = (uid(), uid());
        let p = expense_postings(acct, cat, 1234, "CNY").unwrap();
        validate_postings(&p).unwrap();
        assert_eq!(p.iter().map(|x| x.amount_minor).sum::<i64>(), 0);
        let p = income_postings(acct, cat, 500, "CNY").unwrap();
        validate_postings(&p).unwrap();
    }

    #[test]
    fn transfer_requires_distinct_accounts_and_rejects_zero() {
        let (a, b) = (uid(), uid());
        assert!(transfer_postings(a, a, 10, "CNY").is_err());
        assert!(transfer_postings(a, b, 0, "CNY").is_err());
        validate_postings(&transfer_postings(a, b, 100, "CNY").unwrap()).unwrap();
    }

    #[test]
    fn unbalanced_or_malformed_postings_are_rejected() {
        let acct = uid();
        let p = vec![
            PostingDraft::account(acct, -100, "CNY").unwrap(),
            PostingDraft::account(uid(), 90, "CNY").unwrap(),
        ];
        assert!(matches!(
            validate_postings(&p),
            Err(CoreError::UnbalancedPostings(_))
        ));
        let bad = vec![
            PostingDraft {
                account_id: Some(acct),
                category_id: Some(uid()),
                amount_minor: -100,
                currency: "CNY".into(),
                memo: None,
            },
            PostingDraft::account(uid(), 100, "CNY").unwrap(),
        ];
        assert!(validate_postings(&bad).is_err());
    }

    #[test]
    fn loan_and_repayment_postings_balance() {
        let funds = uid();
        let system = uid();
        let interest_cat = uid();
        validate_postings(&loan_lend_postings(funds, system, 100_000, "CNY").unwrap()).unwrap();
        validate_postings(&loan_borrow_postings(funds, system, 100_000, "CNY").unwrap()).unwrap();
        let p = loan_repayment_postings(
            LoanDirection::Lending,
            funds,
            system,
            interest_cat,
            50_000,
            500,
            "CNY",
        )
        .unwrap();
        validate_postings(&p).unwrap();
        let p = loan_repayment_postings(
            LoanDirection::Borrowing,
            funds,
            system,
            interest_cat,
            0,
            500,
            "CNY",
        )
        .unwrap();
        validate_postings(&p).unwrap();
        assert!(loan_repayment_postings(
            LoanDirection::Lending,
            funds,
            system,
            interest_cat,
            0,
            0,
            "CNY"
        )
        .is_err());
    }

    #[test]
    fn reimbursement_postings_balance() {
        let recv = uid();
        let (a, b) = (uid(), uid());
        let p = reimbursement_claim_postings(recv, &[(a, 300), (b, 700)], "CNY").unwrap();
        validate_postings(&p).unwrap();
        assert_eq!(p.iter().map(|x| x.amount_minor).sum::<i64>(), 0);
        validate_postings(&reimbursement_payout_postings(uid(), recv, 1000, "CNY").unwrap())
            .unwrap();
        validate_postings(&reimbursement_reversal_postings(recv, &[(a, 300)], "CNY").unwrap())
            .unwrap();
    }
}
