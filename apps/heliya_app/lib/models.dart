// Data models and formatting helpers for Heliya.

int _int(dynamic v) => (v as num?)?.toInt() ?? 0;
String _str(dynamic v) => v == null ? '' : v.toString();
String? _optStr(dynamic v) => v?.toString();

class User {
  final String id;
  final String username;
  final String displayName;
  User({required this.id, required this.username, required this.displayName});
  factory User.fromJson(Map<String, dynamic> j) => User(id: _str(j['id']), username: _str(j['username']), displayName: _str(j['display_name']));
}

class Ledger {
  final String id;
  final String name;
  final String baseCurrency;
  final String timezone;
  final String role;
  final bool archived;
  Ledger({required this.id, required this.name, required this.baseCurrency, required this.timezone, required this.role, required this.archived});
  factory Ledger.fromJson(Map<String, dynamic> j) => Ledger(
    id: _str(j['id']), name: _str(j['name']), baseCurrency: _str(j['base_currency']), timezone: _str(j['timezone']),
    role: _str(j['role']), archived: j['archived'] == true,
  );
}

class Member {
  final String userId, username, displayName, role;
  Member({required this.userId, required this.username, required this.displayName, required this.role});
  factory Member.fromJson(Map<String, dynamic> j) => Member(
    userId: _str(j['user_id']), username: _str(j['username']), displayName: _str(j['display_name']), role: _str(j['role']),
  );
}

class Account {
  final String id, ledgerId, name, kind, subtype, currency;
  final int openingBalanceMinor;
  final bool isSystem, archived;
  Account({required this.id, required this.ledgerId, required this.name, required this.kind, required this.subtype, required this.currency, required this.openingBalanceMinor, required this.isSystem, required this.archived});
  factory Account.fromJson(Map<String, dynamic> j) => Account(
    id: _str(j['id']), ledgerId: _str(j['ledger_id']), name: _str(j['name']), kind: _str(j['kind']), subtype: _str(j['subtype']),
    currency: _str(j['currency']), openingBalanceMinor: _int(j['opening_balance_minor']), isSystem: j['is_system'] == true, archived: j['archived'] == true,
  );
}

class Category {
  final String id, ledgerId, name, kind;
  final String? parentId, icon, color;
  final int sortOrder;
  final bool isSystem, archived;
  Category({required this.id, required this.ledgerId, required this.name, required this.kind, this.parentId, this.icon, this.color, required this.sortOrder, required this.isSystem, required this.archived});
  factory Category.fromJson(Map<String, dynamic> j) => Category(
    id: _str(j['id']), ledgerId: _str(j['ledger_id']), name: _str(j['name']), kind: _str(j['kind']),
    parentId: _optStr(j['parent_id']), icon: _optStr(j['icon']), color: _optStr(j['color']), sortOrder: _int(j['sort_order']),
    isSystem: j['is_system'] == true, archived: j['archived'] == true,
  );
}

class Posting {
  final String id, transactionId, currency;
  final String? accountId, categoryId, memo;
  final int amountMinor;
  Posting({required this.id, required this.transactionId, this.accountId, this.categoryId, required this.amountMinor, required this.currency, this.memo});
  factory Posting.fromJson(Map<String, dynamic> j) => Posting(
    id: _str(j['id']), transactionId: _str(j['transaction_id']), accountId: _optStr(j['account_id']), categoryId: _optStr(j['category_id']),
    amountMinor: _int(j['amount_minor']), currency: _str(j['currency']), memo: _optStr(j['memo']),
  );
}

class Txn {
  final String id, ledgerId, kind, occurredOn, source;
  final String? payee, note, externalId, loanId, reimbursementId, voidedAt;
  final List<Posting> postings;
  Txn({required this.id, required this.ledgerId, required this.kind, required this.occurredOn, required this.source, this.payee, this.note, this.externalId, this.loanId, this.reimbursementId, this.voidedAt, required this.postings});
  factory Txn.fromJson(Map<String, dynamic> j) => Txn(
    id: _str(j['id']), ledgerId: _str(j['ledger_id']), kind: _str(j['kind']), occurredOn: _str(j['occurred_on']), source: _str(j['source']),
    payee: _optStr(j['payee']), note: _optStr(j['note']), externalId: _optStr(j['external_id']), loanId: _optStr(j['loan_id']),
    reimbursementId: _optStr(j['reimbursement_id']), voidedAt: _optStr(j['voided_at']),
    postings: ((j['postings'] as List?) ?? const []).map((e) => Posting.fromJson((e as Map).cast<String, dynamic>())).toList(),
  );
  bool get isVoided => voidedAt != null;
  bool get isSystemLinked => const ['loan_lend','loan_borrow','loan_repayment','reimbursement_claim','reimbursement_payout','reimbursement_reversal'].contains(kind);
  bool get isSimple => const ['expense','income','transfer','refund','adjustment'].contains(kind);
  int get displayAmountMinor {
    if (kind == 'expense' || kind == 'refund') {
      return postings.where((p) => p.categoryId != null).fold(0, (a, p) => a + p.amountMinor).abs();
    }
    return postings.where((p) => p.accountId != null && p.amountMinor > 0).fold(0, (a, p) => a + p.amountMinor);
  }
  String? get categoryId => postings.where((p) => p.categoryId != null).map((p) => p.categoryId).firstOrNull;
  List<String> get accountIds => postings.where((p) => p.accountId != null).map((p) => p.accountId!).toList();
}

class CategoryStat {
  final String categoryId, name, kind;
  final int amountMinor;
  CategoryStat({required this.categoryId, required this.name, required this.kind, required this.amountMinor});
  factory CategoryStat.fromJson(Map<String, dynamic> j) => CategoryStat(categoryId: _str(j['category_id']), name: _str(j['name']), kind: _str(j['kind']), amountMinor: _int(j['amount_minor']));
}

class AccountBalance {
  final String accountId, name, kind, subtype, currency;
  final int openingBalanceMinor, balanceMinor;
  final bool isSystem, archived;
  AccountBalance({required this.accountId, required this.name, required this.kind, required this.subtype, required this.currency, required this.openingBalanceMinor, required this.balanceMinor, required this.isSystem, required this.archived});
  factory AccountBalance.fromJson(Map<String, dynamic> j) => AccountBalance(
    accountId: _str(j['account_id']), name: _str(j['name']), kind: _str(j['kind']), subtype: _str(j['subtype']), currency: _str(j['currency']),
    openingBalanceMinor: _int(j['opening_balance_minor']), balanceMinor: _int(j['balance_minor']), isSystem: j['is_system'] == true, archived: j['archived'] == true,
  );
}

class NetWorth {
  final int assetsMinor, liabilitiesMinor, netMinor;
  final String currency;
  NetWorth({required this.assetsMinor, required this.liabilitiesMinor, required this.netMinor, required this.currency});
  factory NetWorth.fromJson(Map<String, dynamic> j) => NetWorth(assetsMinor: _int(j['assets_minor']), liabilitiesMinor: _int(j['liabilities_minor']), netMinor: _int(j['net_minor']), currency: _str(j['currency']));
}

class SummaryData {
  final String from, to, baseCurrency;
  final int incomeMinor, expenseMinor, netMinor;
  final List<CategoryStat> byCategory;
  final List<AccountBalance> balances;
  final NetWorth netWorth;
  SummaryData({required this.from, required this.to, required this.baseCurrency, required this.incomeMinor, required this.expenseMinor, required this.netMinor, required this.byCategory, required this.balances, required this.netWorth});
  factory SummaryData.fromJson(Map<String, dynamic> j) {
    final s = (j['summary'] as Map?)?.cast<String, dynamic>() ?? {};
    final nw = (j['net_worth'] as Map?)?.cast<String, dynamic>() ?? {};
    return SummaryData(
      from: _str(j['from']), to: _str(j['to']), baseCurrency: _str(j['base_currency']),
      incomeMinor: _int(s['income_minor']), expenseMinor: _int(s['expense_minor']), netMinor: _int(s['net_minor']),
      byCategory: ((s['by_category'] as List?) ?? const []).map((e) => CategoryStat.fromJson((e as Map).cast<String, dynamic>())).toList(),
      balances: ((j['balances'] as List?) ?? const []).map((e) => AccountBalance.fromJson((e as Map).cast<String, dynamic>())).toList(),
      netWorth: NetWorth.fromJson(nw),
    );
  }
}

class BudgetItem {
  final String id, month, currency;
  final String? categoryId, categoryName;
  final int amountMinor, spentMinor;
  BudgetItem({required this.id, required this.month, required this.currency, this.categoryId, this.categoryName, required this.amountMinor, required this.spentMinor});
  factory BudgetItem.fromJson(Map<String, dynamic> j) => BudgetItem(
    id: _str(j['id']), month: _str(j['month']), currency: _str(j['currency']), categoryId: _optStr(j['category_id']),
    categoryName: _optStr(j['category_name']), amountMinor: _int(j['amount_minor']), spentMinor: _int(j['spent_minor']),
  );
}

class LoanRepayment {
  final String id, loanId, occurredOn;
  final String? note;
  final int principalMinor, interestMinor;
  LoanRepayment({required this.id, required this.loanId, required this.occurredOn, this.note, required this.principalMinor, required this.interestMinor});
  factory LoanRepayment.fromJson(Map<String, dynamic> j) => LoanRepayment(id: _str(j['id']), loanId: _str(j['loan_id']), occurredOn: _str(j['occurred_on']), note: _optStr(j['note']), principalMinor: _int(j['principal_minor']), interestMinor: _int(j['interest_minor']));
}

class Loan {
  final String id, ledgerId, direction, counterparty, currency, accountId, startDate, status;
  final String? dueDate, note;
  final int principalMinor, interestRateBps, outstandingPrincipalMinor, repaidPrincipalMinor, repaidInterestMinor;
  final bool isOverdue;
  final List<LoanRepayment> repayments;
  Loan({required this.id, required this.ledgerId, required this.direction, required this.counterparty, required this.currency, required this.accountId, required this.startDate, this.dueDate, this.note, required this.status, required this.principalMinor, required this.interestRateBps, required this.outstandingPrincipalMinor, required this.repaidPrincipalMinor, required this.repaidInterestMinor, required this.isOverdue, required this.repayments});
  factory Loan.fromJson(Map<String, dynamic> j) => Loan(
    id: _str(j['id']), ledgerId: _str(j['ledger_id']), direction: _str(j['direction']), counterparty: _str(j['counterparty']), currency: _str(j['currency']),
    accountId: _str(j['account_id']), startDate: _str(j['start_date']), dueDate: _optStr(j['due_date']), note: _optStr(j['note']), status: _str(j['status']),
    principalMinor: _int(j['principal_minor']), interestRateBps: _int(j['interest_rate_bps']), outstandingPrincipalMinor: _int(j['outstanding_principal_minor']),
    repaidPrincipalMinor: _int(j['repaid_principal_minor']), repaidInterestMinor: _int(j['repaid_interest_minor']), isOverdue: j['is_overdue'] == true,
    repayments: ((j['repayments'] as List?) ?? const []).map((e) => LoanRepayment.fromJson((e as Map).cast<String, dynamic>())).toList(),
  );
  bool get isLending => direction == 'lending';
}

class ReimbursementItem {
  final String id, transactionId, categoryId;
  final String? categoryName, payee, note, occurredOn;
  final int amountMinor;
  ReimbursementItem({required this.id, required this.transactionId, required this.categoryId, this.categoryName, this.payee, this.note, this.occurredOn, required this.amountMinor});
  factory ReimbursementItem.fromJson(Map<String, dynamic> j) => ReimbursementItem(
    id: _str(j['id']), transactionId: _str(j['transaction_id']), categoryId: _str(j['category_id']), categoryName: _optStr(j['category_name']),
    payee: _optStr(j['payee']), note: _optStr(j['note']), occurredOn: _optStr(j['occurred_on']), amountMinor: _int(j['amount_minor']),
  );
}

class ReimbursementPayout {
  final String id, accountId, occurredOn;
  final int amountMinor;
  final String? note;
  ReimbursementPayout({required this.id, required this.accountId, required this.occurredOn, required this.amountMinor, this.note});
  factory ReimbursementPayout.fromJson(Map<String, dynamic> j) => ReimbursementPayout(id: _str(j['id']), accountId: _str(j['account_id']), occurredOn: _str(j['occurred_on']), amountMinor: _int(j['amount_minor']), note: _optStr(j['note']));
}

class Reimbursement {
  final String id, ledgerId, title, status, currency;
  final String? note, approvedBy, claimTransactionId;
  final int totalMinor, paidMinor, remainingMinor;
  final List<ReimbursementItem> items;
  final List<ReimbursementPayout> payouts;
  Reimbursement({required this.id, required this.ledgerId, required this.title, required this.status, required this.currency, this.note, this.approvedBy, this.claimTransactionId, required this.totalMinor, required this.paidMinor, required this.remainingMinor, required this.items, required this.payouts});
  factory Reimbursement.fromJson(Map<String, dynamic> j) => Reimbursement(
    id: _str(j['id']), ledgerId: _str(j['ledger_id']), title: _str(j['title']), status: _str(j['status']), currency: _str(j['currency']),
    note: _optStr(j['note']), approvedBy: _optStr(j['approved_by']), claimTransactionId: _optStr(j['claim_transaction_id']),
    totalMinor: _int(j['total_minor']), paidMinor: _int(j['paid_minor']), remainingMinor: _int(j['remaining_minor']),
    items: ((j['items'] as List?) ?? const []).map((e) => ReimbursementItem.fromJson((e as Map).cast<String, dynamic>())).toList(),
    payouts: ((j['payouts'] as List?) ?? const []).map((e) => ReimbursementPayout.fromJson((e as Map).cast<String, dynamic>())).toList(),
  );
}

// ---------------------------------------------------------------------------
// Formatting and labels
// ---------------------------------------------------------------------------

String two(int n) => n.toString().padLeft(2, '0');
String dateStr(DateTime d) => '${d.year}-${two(d.month)}-${two(d.day)}';
String monthStr(DateTime d) => '${d.year}-${two(d.month)}';
DateTime monthStart(DateTime d) => DateTime(d.year, d.month, 1);
DateTime monthEnd(DateTime d) => DateTime(d.year, d.month + 1, 0);
String monthTitle(DateTime d) => '${d.year} 年 ${d.month} 月';

int currencyDigits(String currency) {
  const zero = {'JPY', 'KRW', 'VND', 'CLP', 'ISK'};
  const three = {'BHD', 'IQD', 'JOD', 'KWD', 'LYD', 'OMR', 'TND'};
  if (zero.contains(currency.toUpperCase())) return 0;
  if (three.contains(currency.toUpperCase())) return 3;
  return 2;
}

String formatMinor(int minor, {String currency = 'CNY', bool symbol = true}) {
  final digits = currencyDigits(currency);
  final neg = minor < 0;
  final abs = minor.abs();
  final factor = digits == 0 ? 1 : (digits == 3 ? 1000 : 100);
  final whole = abs ~/ factor;
  final frac = abs % factor;
  final wholeStr = whole.toString().replaceAllMapped(RegExp(r'\B(?=(\d{3})+(?!\d))'), (m) => ',');
  String body;
  if (digits == 0) {
    body = wholeStr;
  } else {
    body = '$wholeStr.${frac.toString().padLeft(digits, '0')}';
  }
  final prefix = neg ? '-' : '';
  final sym = !symbol ? '' : (currency == 'CNY' ? '¥' : '$currency ');
  return '$prefix$sym$body';
}

int parseAmountToMinor(String input, {String currency = 'CNY'}) {
  final digits = currencyDigits(currency);
  final cleaned = input.trim().replaceAll(',', '').replaceAll('，', '');
  if (cleaned.isEmpty) throw const FormatException('请输入金额');
  final neg = cleaned.startsWith('-');
  final body = cleaned.replaceFirst(RegExp(r'^[+-]'), '');
  final parts = body.split('.');
  if (parts.length > 2) throw const FormatException('金额格式不正确');
  final whole = parts[0].isEmpty ? '0' : parts[0];
  var frac = parts.length == 2 ? parts[1] : '';
  if (!RegExp(r'^\d+$').hasMatch(whole) || (frac.isNotEmpty && !RegExp(r'^\d+$').hasMatch(frac))) {
    throw const FormatException('金额格式不正确');
  }
  if (frac.length > digits) {
    if (digits == 0) throw const FormatException('该币种不支持小数');
    throw FormatException('最多输入 $digits 位小数');
  }
  frac = frac.padRight(digits, '0');
  final value = int.parse(whole) * (digits == 0 ? 1 : (digits == 3 ? 1000 : 100)) + (digits == 0 ? 0 : int.parse(frac));
  return neg ? -value : value;
}

String kindLabel(String kind) => switch (kind) {
  'expense' => '支出', 'income' => '收入', 'transfer' => '转账', 'refund' => '退款', 'adjustment' => '余额调整',
  'loan_lend' => '借出', 'loan_borrow' => '借入', 'loan_repayment' => '还款',
  'reimbursement_claim' => '报销确认', 'reimbursement_payout' => '报销到账', 'reimbursement_reversal' => '报销冲销',
  _ => kind,
};

String subtypeLabel(String subtype) => switch (subtype) {
  'cash' => '现金', 'debit_card' => '储蓄卡', 'credit_card' => '信用卡', 'e_wallet' => '电子钱包',
  'receivable' => '应收款', 'payable' => '应付款', 'investment' => '投资', _ => '其他',
};

String roleLabel(String role) => switch (role) {
  'owner' => '所有者', 'admin' => '管理员', 'editor' => '记账员', 'approver' => '审批人', 'auditor' => '审计员', 'viewer' => '只读', _ => role,
};

String reimbStatusLabel(String s) => switch (s) {
  'pending' => '待审批', 'approved' => '已批准', 'partially_paid' => '部分到账', 'paid' => '已到账', 'rejected' => '已驳回', 'cancelled' => '已取消', _ => s,
};

String loanStatusLabel(String s) => switch (s) {
  'active' => '进行中', 'settled' => '已结清', 'written_off' => '已核销', _ => s,
};

String relativeDateLabel(String dateStr) {
  final d = DateTime.tryParse(dateStr);
  if (d == null) return dateStr;
  final now = DateTime.now();
  final today = DateTime(now.year, now.month, now.day);
  final diff = today.difference(DateTime(d.year, d.month, d.day)).inDays;
  if (diff == 0) return '今天';
  if (diff == 1) return '昨天';
  if (diff == 2) return '前天';
  return '${d.month} 月 ${d.day} 日';
}

String compactDateLabel(String dateStr) {
  final d = DateTime.tryParse(dateStr);
  if (d == null) return dateStr;
  final now = DateTime.now();
  if (d.year == now.year) return '${d.month}月${d.day}日';
  return '${d.year}年${d.month}月${d.day}日';
}
