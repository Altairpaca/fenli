import 'package:flutter/foundation.dart' show ChangeNotifier, kIsWeb;
import 'package:shared_preferences/shared_preferences.dart';

import 'api.dart';
import 'models.dart';

class AppState extends ChangeNotifier {
  final ApiClient api = ApiClient();
  SharedPreferences? _prefs;
  bool initialized = false;
  bool busy = false;
  User? user;
  List<Ledger> ledgers = [];
  Ledger? ledger;
  List<Account> accounts = [];
  List<Category> categories = [];
  List<Member> members = [];
  List<Txn> txns = [];
  SummaryData? summary;
  List<BudgetItem> budgets = [];
  List<Loan> loans = [];
  List<Reimbursement> reimbursements = [];
  DateTime month = monthStart(DateTime.now());
  int tabIndex = 0;
  String? lastError;

  void goTab(int index) { tabIndex = index; notifyListeners(); }

  String get serverUrl => api.baseUrl;
  String get myRole => ledger?.role ?? 'viewer';
  bool get canEdit => const ['owner', 'admin', 'editor'].contains(myRole);
  bool get canApprove => const ['owner', 'admin', 'approver'].contains(myRole);
  bool get canManage => const ['owner', 'admin'].contains(myRole);
  bool get canManageMembers => canManage;
  bool get canAudit => const ['owner', 'admin', 'auditor'].contains(myRole);
  bool get isOwner => myRole == 'owner';

  static String get defaultServer {
    const env = String.fromEnvironment('HELIYA_SERVER', defaultValue: '');
    if (env.isNotEmpty) return env;
    if (kIsWeb && Uri.base.scheme.startsWith('http')) return Uri.base.origin;
    return 'http://127.0.0.1:8787';
  }

  Future<void> init() async {
    _prefs = await SharedPreferences.getInstance();
    api.setBaseUrl(_prefs?.getString('heliya_server_url') ?? defaultServer);
    final savedToken = _prefs?.getString('heliya_auth_token');
    if (savedToken != null && savedToken.isNotEmpty) {
      api.token = savedToken;
      try {
        user = User.fromJson(await api.me());
        await loadLedgers(notify: false);
      } catch (_) {
        api.token = null;
        user = null;
        await _prefs?.remove('heliya_auth_token');
      }
    }
    initialized = true;
    notifyListeners();
  }

  Future<void> _persist() async {
    await _prefs?.setString('heliya_server_url', api.baseUrl);
    if (api.token != null) {
      await _prefs?.setString('heliya_auth_token', api.token!);
    } else {
      await _prefs?.remove('heliya_auth_token');
    }
  }

  Future<void> authenticate({required String serverUrl, required String username, required String password, bool register = false, String? displayName}) async {
    busy = true; lastError = null; notifyListeners();
    try {
      api.setBaseUrl(serverUrl);
      _prefs ??= await SharedPreferences.getInstance();
      final Map<String, dynamic> r = register ? await api.register(username, password, displayName: displayName) : await api.login(username, password);
      api.token = r['token'] as String;
      user = User.fromJson((r['user'] as Map).cast<String, dynamic>());
      await _persist();
      await loadLedgers(notify: false);
    } catch (e) {
      lastError = e.toString();
      rethrow;
    } finally {
      busy = false; notifyListeners();
    }
  }

  Future<void> logout() async {
    try { await api.logout(); } catch (_) {}
    api.token = null; user = null; ledgers = []; ledger = null; accounts = []; categories = []; members = []; txns = []; summary = null; budgets = []; loans = []; reimbursements = [];
    await _persist();
    notifyListeners();
  }

  Future<void> loadLedgers({bool notify = true}) async {
    try {
      final raw = await api.listLedgers();
      ledgers = raw.map((e) => Ledger.fromJson((e as Map).cast<String, dynamic>())).toList();
      if (ledger == null || !ledgers.any((l) => l.id == ledger!.id)) {
        ledger = ledgers.isEmpty ? null : ledgers.first;
      }
      if (ledger != null) {
        await loadLedgerData();
      } else {
        if (notify) notifyListeners();
      }
    } catch (e) {
      lastError = e.toString();
      rethrow;
    }
  }

  Future<void> selectLedger(Ledger l) async {
    ledger = l;
    month = monthStart(DateTime.now());
    accounts = []; categories = []; members = []; txns = []; summary = null; budgets = []; loans = []; reimbursements = [];
    notifyListeners();
    await loadLedgerData();
  }

  Future<void> createLedger(String name) async {
    busy = true; notifyListeners();
    try {
      final r = await api.createLedger(name);
      final l = Ledger.fromJson(r);
      ledgers.insert(0, l);
      ledger = l;
      await loadLedgerData(notify: false);
    } finally { busy = false; notifyListeners(); }
  }

  Future<void> loadLedgerData({bool notify = true}) async {
    final l = ledger;
    if (l == null) return;
    final from = dateStr(month);
    final to = dateStr(monthEnd(month));
    final results = await Future.wait<dynamic>([
      api.listAccounts(l.id),
      api.listCategories(l.id),
      api.listMembers(l.id),
      api.listTransactions(l.id, from: from, to: to),
      api.summary(l.id, from, to),
      api.listBudgets(l.id, monthStr(month)),
      api.listLoans(l.id),
      api.listReimbursements(l.id),
    ]);
    accounts = (results[0] as List).map((e) => Account.fromJson((e as Map).cast<String, dynamic>())).toList();
    categories = (results[1] as List).map((e) => Category.fromJson((e as Map).cast<String, dynamic>())).toList();
    members = (results[2] as List).map((e) => Member.fromJson((e as Map).cast<String, dynamic>())).toList();
    txns = (results[3] as List).map((e) => Txn.fromJson((e as Map).cast<String, dynamic>())).toList();
    summary = SummaryData.fromJson((results[4] as Map).cast<String, dynamic>());
    budgets = (results[5] as List).map((e) => BudgetItem.fromJson((e as Map).cast<String, dynamic>())).toList();
    loans = (results[6] as List).map((e) => Loan.fromJson((e as Map).cast<String, dynamic>())).toList();
    reimbursements = (results[7] as List).map((e) => Reimbursement.fromJson((e as Map).cast<String, dynamic>())).toList();
    if (notify) notifyListeners();
  }

  Future<void> reload() async {
    busy = true; notifyListeners();
    try {
      await loadLedgers(notify: false);
      if (ledger != null) await loadLedgerData(notify: false);
    } catch (e) {
      lastError = e.toString();
      rethrow;
    } finally { busy = false; notifyListeners(); }
  }

  Future<void> changeMonth(int delta) async {
    month = DateTime(month.year, month.month + delta, 1);
    notifyListeners();
    busy = true;
    try { await loadLedgerData(notify: false); } finally { busy = false; notifyListeners(); }
  }

  Future<T> _action<T>(Future<T> Function() fn, {bool reload = true}) async {
    busy = true; lastError = null; notifyListeners();
    try {
      final result = await fn();
      if (reload && ledger != null) {
        await loadLedgerData(notify: false);
      }
      return result;
    } catch (e) {
      lastError = e.toString();
      rethrow;
    } finally {
      busy = false; notifyListeners();
    }
  }

  Account? accountById(String? id) => id == null ? null : accounts.where((a) => a.id == id).firstOrNull;
  Category? categoryById(String? id) => id == null ? null : categories.where((c) => c.id == id).firstOrNull;
  String accountName(String? id) => accountById(id)?.name ?? '';
  String categoryName(String? id) => categoryById(id)?.name ?? '';
  List<Account> get userAccounts => accounts.where((a) => !a.isSystem).toList();
  List<Account> get assetAccounts => accounts.where((a) => !a.isSystem && !a.archived && a.kind == 'asset').toList();
  List<Category> get expenseCategories => categories.where((c) => c.kind == 'expense' && !c.isSystem && !c.archived).toList();
  List<Category> get incomeCategories => categories.where((c) => c.kind == 'income' && !c.isSystem && !c.archived).toList();

  Future<void> addTransaction(Map<String, dynamic> body) => _action(() => api.createTransaction(ledger!.id, body));
  Future<void> editTransaction(String id, Map<String, dynamic> body) => _action(() => api.updateTransaction(ledger!.id, id, body));
  Future<void> deleteTransaction(String id) => _action(() => api.deleteTransaction(ledger!.id, id));

  Future<void> addAccount(Map<String, dynamic> body) => _action(() => api.createAccount(ledger!.id, body));
  Future<void> editAccount(String id, Map<String, dynamic> body) => _action(() => api.updateAccount(ledger!.id, id, body));
  Future<void> addCategory(Map<String, dynamic> body) => _action(() => api.createCategory(ledger!.id, body));
  Future<void> editCategory(String id, Map<String, dynamic> body) => _action(() => api.updateCategory(ledger!.id, id, body));

  Future<void> saveBudget({required String month, String? categoryId, required int amountMinor}) => _action(() => api.upsertBudget(ledger!.id, {'month': month, 'category_id': ?categoryId, 'amount_minor': amountMinor}));

  Future<void> addLoan(Map<String, dynamic> body) => _action(() => api.createLoan(ledger!.id, body));
  Future<void> repayLoan(String loanId, Map<String, dynamic> body) => _action(() => api.repayLoan(ledger!.id, loanId, body));

  Future<void> addReimbursement(Map<String, dynamic> body) => _action(() => api.createReimbursement(ledger!.id, body));
  Future<void> approveReimbursement(String id) => _action(() => api.approveReimbursement(ledger!.id, id));
  Future<void> rejectReimbursement(String id) => _action(() => api.rejectReimbursement(ledger!.id, id));
  Future<void> payoutReimbursement(String id, Map<String, dynamic> body) => _action(() => api.payoutReimbursement(ledger!.id, id, body));

  Future<void> addMember(String username, String role) => _action(() => api.addMember(ledger!.id, username, role));
  Future<void> updateMember(String userId, String role) => _action(() => api.updateMember(ledger!.id, userId, role));
  Future<void> removeMember(String userId) => _action(() => api.removeMember(ledger!.id, userId));
  Future<void> transferOwnership(String userId) => _action(() async {
    await api.transferOwnership(ledger!.id, userId);
    await loadLedgers(notify: false);
  });
}
