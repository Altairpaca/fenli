import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

class ApiException implements Exception {
  final int statusCode;
  final String code;
  final String message;
  ApiException(this.statusCode, this.code, this.message);
  @override
  String toString() => message;
}

class ApiClient {
  String baseUrl;
  String? token;

  ApiClient({this.baseUrl = 'http://127.0.0.1:8787'});

  void setBaseUrl(String url) {
    var u = url.trim();
    if (u.isEmpty) u = 'http://127.0.0.1:8787';
    if (!u.startsWith('http://') && !u.startsWith('https://')) u = 'http://$u';
    while (u.endsWith('/')) { u = u.substring(0, u.length - 1); }
    baseUrl = u;
  }

  Uri _uri(String path, [Map<String, String>? query]) {
    final u = Uri.parse('$baseUrl$path');
    if (query == null || query.isEmpty) return u;
    return u.replace(queryParameters: {...u.queryParameters, ...query});
  }

  Map<String, String> get _headers {
    final h = <String, String>{'Accept': 'application/json'};
    if (token != null && token!.isNotEmpty) h['Authorization'] = 'Bearer ${token!}';
    return h;
  }

  Never _throwFrom(http.Response resp) {
    String message = '请求失败（HTTP ${resp.statusCode}）';
    String code = 'http_error';
    try {
      final j = jsonDecode(utf8.decode(resp.bodyBytes)) as Map<String, dynamic>;
      final e = j['error'];
      if (e is Map) {
        message = (e['message'] ?? message).toString();
        code = (e['code'] ?? code).toString();
      }
    } catch (_) {}
    throw ApiException(resp.statusCode, code, message);
  }

  dynamic _decode(http.Response resp) {
    if (resp.statusCode < 200 || resp.statusCode >= 300) _throwFrom(resp);
    final ct = resp.headers['content-type'] ?? '';
    if (ct.contains('application/json')) {
      if (resp.bodyBytes.isEmpty) return null;
      return jsonDecode(utf8.decode(resp.bodyBytes));
    }
    return utf8.decode(resp.bodyBytes, allowMalformed: true);
  }

  Future<dynamic> _send(String method, String path, {Object? body, Map<String, String>? query}) async {
    try {
      final req = http.Request(method, _uri(path, query));
      req.headers.addAll(_headers);
      if (body != null) {
        req.headers['Content-Type'] = 'application/json; charset=utf-8';
        req.body = jsonEncode(body);
      }
      final streamed = await req.send().timeout(const Duration(seconds: 25));
      final resp = await http.Response.fromStream(streamed);
      return _decode(resp);
    } on ApiException { rethrow; }
    on TimeoutException { throw ApiException(0, 'timeout', '连接服务器超时，请检查服务器地址和网络'); }
    catch (e) { throw ApiException(0, 'network_error', '无法连接服务器：$e'); }
  }

  Future<Map<String, dynamic>> login(String username, String password) async {
    final r = await _send('POST', '/api/v1/auth/login', body: {'username': username, 'password': password});
    return (r as Map).cast<String, dynamic>();
  }

  Future<Map<String, dynamic>> register(String username, String password, {String? displayName}) async {
    final r = await _send('POST', '/api/v1/auth/register', body: {'username': username, 'password': password, 'display_name': displayName});
    return (r as Map).cast<String, dynamic>();
  }

  Future<void> logout() async { await _send('POST', '/api/v1/auth/logout'); }

  Future<Map<String, dynamic>> me() async => ((await _send('GET', '/api/v1/auth/me')) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listLedgers() async => (await _send('GET', '/api/v1/ledgers')) as List<dynamic>;
  Future<Map<String, dynamic>> createLedger(String name) async => ((await _send('POST', '/api/v1/ledgers', body: {'name': name})) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> updateLedger(String ledgerId, Map<String, dynamic> body) async => ((await _send('PATCH', '/api/v1/ledgers/$ledgerId', body: body)) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listMembers(String ledgerId) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/members')) as List<dynamic>;
  Future<Map<String, dynamic>> addMember(String ledgerId, String username, String role) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/members', body: {'username': username, 'role': role})) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> updateMember(String ledgerId, String userId, String role) async => ((await _send('PATCH', '/api/v1/ledgers/$ledgerId/members/$userId', body: {'role': role})) as Map).cast<String, dynamic>();
  Future<void> removeMember(String ledgerId, String userId) async { await _send('DELETE', '/api/v1/ledgers/$ledgerId/members/$userId'); }
  Future<void> transferOwnership(String ledgerId, String userId) async { await _send('POST', '/api/v1/ledgers/$ledgerId/transfer-ownership', body: {'user_id': userId}); }

  Future<List<dynamic>> listAccounts(String ledgerId) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/accounts')) as List<dynamic>;
  Future<Map<String, dynamic>> createAccount(String ledgerId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/accounts', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> updateAccount(String ledgerId, String accountId, Map<String, dynamic> body) async => ((await _send('PATCH', '/api/v1/ledgers/$ledgerId/accounts/$accountId', body: body)) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listCategories(String ledgerId) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/categories')) as List<dynamic>;
  Future<Map<String, dynamic>> createCategory(String ledgerId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/categories', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> updateCategory(String ledgerId, String categoryId, Map<String, dynamic> body) async => ((await _send('PATCH', '/api/v1/ledgers/$ledgerId/categories/$categoryId', body: body)) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listTransactions(String ledgerId, {String? from, String? to, String? accountId, String? kind, String? q}) async {
    final query = <String, String>{'limit': '500'};
    if (from != null) query['from'] = from;
    if (to != null) query['to'] = to;
    if (accountId != null) query['account_id'] = accountId;
    if (kind != null) query['kind'] = kind;
    if (q != null && q.isNotEmpty) query['q'] = q;
    return (await _send('GET', '/api/v1/ledgers/$ledgerId/transactions', query: query)) as List<dynamic>;
  }
  Future<Map<String, dynamic>> createTransaction(String ledgerId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/transactions', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> updateTransaction(String ledgerId, String txnId, Map<String, dynamic> body) async => ((await _send('PUT', '/api/v1/ledgers/$ledgerId/transactions/$txnId', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> deleteTransaction(String ledgerId, String txnId) async => ((await _send('DELETE', '/api/v1/ledgers/$ledgerId/transactions/$txnId')) as Map).cast<String, dynamic>();

  Future<Map<String, dynamic>> summary(String ledgerId, String from, String to) async => ((await _send('GET', '/api/v1/ledgers/$ledgerId/reports/summary', query: {'from': from, 'to': to})) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listBudgets(String ledgerId, String month) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/budgets', query: {'month': month})) as List<dynamic>;
  Future<Map<String, dynamic>> upsertBudget(String ledgerId, Map<String, dynamic> body) async => ((await _send('PUT', '/api/v1/ledgers/$ledgerId/budgets', body: body)) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listLoans(String ledgerId) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/loans')) as List<dynamic>;
  Future<Map<String, dynamic>> createLoan(String ledgerId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/loans', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> repayLoan(String ledgerId, String loanId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/loans/$loanId/repayments', body: body)) as Map).cast<String, dynamic>();

  Future<List<dynamic>> listReimbursements(String ledgerId) async => (await _send('GET', '/api/v1/ledgers/$ledgerId/reimbursements')) as List<dynamic>;
  Future<Map<String, dynamic>> createReimbursement(String ledgerId, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/reimbursements', body: body)) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> approveReimbursement(String ledgerId, String id) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/reimbursements/$id/approve')) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> rejectReimbursement(String ledgerId, String id) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/reimbursements/$id/reject')) as Map).cast<String, dynamic>();
  Future<Map<String, dynamic>> payoutReimbursement(String ledgerId, String id, Map<String, dynamic> body) async => ((await _send('POST', '/api/v1/ledgers/$ledgerId/reimbursements/$id/payout', body: body)) as Map).cast<String, dynamic>();

  Future<Map<String, dynamic>> previewImport(String ledgerId, String filename, Uint8List bytes) async {
    final req = http.MultipartRequest('POST', _uri('/api/v1/ledgers/$ledgerId/imports/preview'));
    req.headers.addAll(_headers);
    req.files.add(http.MultipartFile.fromBytes('file', bytes, filename: filename));
    final streamed = await req.send().timeout(const Duration(seconds: 40));
    final resp = await http.Response.fromStream(streamed);
    return ((_decode(resp)) as Map).cast<String, dynamic>();
  }

  Future<Map<String, dynamic>> commitImport(String ledgerId, String filename, Uint8List bytes, {required String accountId, String? defaultExpenseCategoryId, String? defaultIncomeCategoryId}) async {
    final req = http.MultipartRequest('POST', _uri('/api/v1/ledgers/$ledgerId/imports/commit'));
    req.headers.addAll(_headers);
    req.fields['account_id'] = accountId;
    if (defaultExpenseCategoryId != null) req.fields['default_expense_category_id'] = defaultExpenseCategoryId;
    if (defaultIncomeCategoryId != null) req.fields['default_income_category_id'] = defaultIncomeCategoryId;
    req.files.add(http.MultipartFile.fromBytes('file', bytes, filename: filename));
    final streamed = await req.send().timeout(const Duration(seconds: 60));
    final resp = await http.Response.fromStream(streamed);
    return ((_decode(resp)) as Map).cast<String, dynamic>();
  }

  Future<Uint8List> exportLedger(String ledgerId, String format) async {
    final req = http.Request('GET', _uri('/api/v1/ledgers/$ledgerId/export', {'format': format}));
    req.headers.addAll(_headers);
    final streamed = await req.send().timeout(const Duration(seconds: 40));
    final resp = await http.Response.fromStream(streamed);
    if (resp.statusCode < 200 || resp.statusCode >= 300) _throwFrom(resp);
    return resp.bodyBytes;
  }
}
