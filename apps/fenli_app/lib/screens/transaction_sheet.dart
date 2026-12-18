import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../theme.dart';
import '../widgets.dart';

Future<void> showTransactionSheet(BuildContext context, {Txn? txn, DateTime? initialDate}) async {
  final app = AppScope.read(context);
  if (txn != null && !txn.isSimple) {
    showToast(context, '借贷/报销生成的系统交易请在对应页面处理', error: true);
    return;
  }
  await showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    builder: (ctx) => AppScope(state: app, child: TransactionSheet(txn: txn, initialDate: initialDate)),
  );
}

class TransactionSheet extends StatefulWidget {
  final Txn? txn;
  final DateTime? initialDate;
  const TransactionSheet({super.key, this.txn, this.initialDate});
  @override
  State<TransactionSheet> createState() => _TransactionSheetState();
}

class _TransactionSheetState extends State<TransactionSheet> {
  final _amount = TextEditingController();
  final _payee = TextEditingController();
  final _note = TextEditingController();
  String _kind = 'expense';
  String? _accountId;
  String? _toAccountId;
  String? _categoryId;
  late DateTime _date;
  bool _saving = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    final app = AppScope.read(context);
    final t = widget.txn;
    _date = widget.initialDate ?? DateTime.tryParse(t?.occurredOn ?? '') ?? DateTime.now();
    if (t != null) {
      _kind = t.kind;
      _amount.text = formatMinor(t.displayAmountMinor, currency: app.ledger?.baseCurrency ?? 'CNY', symbol: false).replaceAll(',', '');
      _payee.text = t.payee ?? '';
      _note.text = t.note ?? '';
      if (t.kind == 'transfer') {
        final ids = t.accountIds;
        for (final p in t.postings) {
          if (p.accountId == null) continue;
          if (p.amountMinor < 0 && _accountId == null) _accountId = p.accountId;
          if (p.amountMinor > 0 && _toAccountId == null) _toAccountId = p.accountId;
        }
        if (_accountId == null && ids.isNotEmpty) _accountId = ids.first;
        if (_toAccountId == null && ids.length > 1) _toAccountId = ids[1];
      } else {
        _accountId = t.postings.where((p) => p.accountId != null).map((p) => p.accountId).firstOrNull;
        _categoryId = t.categoryId;
      }
    } else {
      final accts = app.accounts.where((a) => !a.isSystem && !a.archived).toList();
      _accountId = (accts.where((a) => a.kind == 'asset').firstOrNull ?? accts.firstOrNull)?.id;
      _categoryId = app.expenseCategories.firstOrNull?.id;
    }
    _ensureDefaults();
  }

  void _ensureDefaults() {
    final app = AppScope.read(context);
    final accts = app.accounts.where((a) => !a.isSystem && !a.archived).toList();
    if (_accountId == null || !accts.any((a) => a.id == _accountId)) {
      _accountId = (accts.where((a) => a.kind == 'asset').firstOrNull ?? accts.firstOrNull)?.id;
    }
    if (_kind == 'transfer') {
      if (_toAccountId == null || !accts.any((a) => a.id == _toAccountId) || _toAccountId == _accountId) {
        _toAccountId = accts.where((a) => a.id != _accountId).firstOrNull?.id;
      }
    } else {
      final cats = _kind == 'income' ? app.incomeCategories : app.expenseCategories;
      if (_categoryId == null || !cats.any((c) => c.id == _categoryId)) {
        _categoryId = cats.firstOrNull?.id;
      }
    }
  }

  @override
  void dispose() {
    _amount.dispose(); _payee.dispose(); _note.dispose();
    super.dispose();
  }

  Future<void> _pickDate() async {
    final picked = await showDatePicker(context: context, initialDate: _date, firstDate: DateTime(2000), lastDate: DateTime(2100));
    if (picked != null) setState(() => _date = picked);
  }

  Future<void> _save() async {
    final app = AppScope.read(context);
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    late final int amountMinor;
    try {
      amountMinor = parseAmountToMinor(_amount.text, currency: currency);
      if (amountMinor <= 0) throw const FormatException('金额必须大于 0');
    } on FormatException catch (e) {
      setState(() => _error = e.message);
      return;
    }
    if (_accountId == null) { setState(() => _error = '请选择账户'); return; }
    if (_kind == 'transfer') {
      if (_toAccountId == null) { setState(() => _error = '请选择转入账户'); return; }
      if (_toAccountId == _accountId) { setState(() => _error = '转出和转入账户不能相同'); return; }
    } else if (_categoryId == null) {
      setState(() => _error = _kind == 'income' ? '请选择收入分类' : '请选择支出分类'); return;
    }
    final body = <String, dynamic>{
      'kind': _kind,
      'amount_minor': amountMinor,
      'occurred_on': dateStr(_date),
      if (_kind == 'transfer') ...{'from_account_id': _accountId, 'to_account_id': _toAccountId, 'note': _note.text.trim().isEmpty ? null : _note.text.trim()}
      else ...{
        'account_id': _accountId, 'category_id': _categoryId,
        if (_kind != 'adjustment') 'payee': _payee.text.trim().isEmpty ? null : _payee.text.trim(),
        'note': _note.text.trim().isEmpty ? null : _note.text.trim(),
      },
    };
    setState(() { _saving = true; _error = null; });
    try {
      if (widget.txn == null) {
        await app.addTransaction(body);
      } else {
        await app.editTransaction(widget.txn!.id, body);
      }
      if (mounted) Navigator.of(context).pop();
      if (mounted) showToast(context, widget.txn == null ? '已记一笔' : '已更新交易');
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final accts = app.accounts.where((a) => !a.isSystem && !a.archived).toList();
    final cats = _kind == 'income' ? app.incomeCategories : app.expenseCategories;
    final bottomInset = MediaQuery.of(context).viewInsets.bottom;
    return Padding(
      padding: EdgeInsets.only(bottom: bottomInset),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.of(context).size.height * 0.92, maxWidth: 640),
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(22, 6, 22, 24),
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [
              Expanded(child: Text(widget.txn == null ? '记一笔' : '编辑交易', style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800))),
              IconButton(onPressed: _saving ? null : () => Navigator.pop(context), icon: const Icon(Icons.close_rounded)),
            ]),
            const SizedBox(height: 8),
            SegmentedButton<String>(
              segments: const [
                ButtonSegment(value: 'expense', label: Text('支出'), icon: Icon(Icons.north_east_rounded, size: 16)),
                ButtonSegment(value: 'income', label: Text('收入'), icon: Icon(Icons.south_west_rounded, size: 16)),
                ButtonSegment(value: 'transfer', label: Text('转账'), icon: Icon(Icons.swap_horiz_rounded, size: 16)),
                ButtonSegment(value: 'refund', label: Text('退款'), icon: Icon(Icons.undo_rounded, size: 16)),
              ],
              selected: {_kind},
              onSelectionChanged: _saving ? null : (v) {
                setState(() {
                  _kind = v.first;
                  _error = null;
                  if (_kind == 'income') {
                    _categoryId = app.incomeCategories.firstOrNull?.id;
                  } else if (_kind != 'transfer') {
                    _categoryId = app.expenseCategories.firstOrNull?.id;
                  }
                  _ensureDefaults();
                });
              },
              showSelectedIcon: false,
            ),
            const SizedBox(height: 16),
            AmountInput(controller: _amount, currency: app.ledger?.baseCurrency ?? 'CNY', label: _kind == 'refund' ? '退款金额' : '金额', autofocus: widget.txn == null),
            const SizedBox(height: 14),
            Row(children: [
              Expanded(child: InkWell(
                borderRadius: BorderRadius.circular(14),
                onTap: _saving ? null : _pickDate,
                child: InputDecorator(
                  decoration: const InputDecoration(labelText: '日期', prefixIcon: Icon(Icons.calendar_today_outlined)),
                  child: Text('${_date.year} 年 ${_date.month} 月 ${_date.day} 日', style: const TextStyle(fontWeight: FontWeight.w600)),
                ),
              )),
            ]),
            const SizedBox(height: 14),
            if (_kind == 'transfer') ...[
              DropdownButtonFormField<String>(
                initialValue: _accountId,
                decoration: const InputDecoration(labelText: '转出账户', prefixIcon: Icon(Icons.account_balance_wallet_outlined)),
                items: accts.map((a) => DropdownMenuItem(value: a.id, child: Text('${a.name} · ${subtypeLabel(a.subtype)}'))).toList(),
                onChanged: _saving ? null : (v) => setState(() { _accountId = v; _ensureDefaults(); }),
              ),
              const SizedBox(height: 12),
              DropdownButtonFormField<String>(
                initialValue: _toAccountId,
                decoration: const InputDecoration(labelText: '转入账户', prefixIcon: Icon(Icons.savings_outlined)),
                items: accts.where((a) => a.id != _accountId).map((a) => DropdownMenuItem(value: a.id, child: Text('${a.name} · ${subtypeLabel(a.subtype)}'))).toList(),
                onChanged: _saving ? null : (v) => setState(() => _toAccountId = v),
              ),
            ] else ...[
              DropdownButtonFormField<String>(
                initialValue: _accountId,
                decoration: InputDecoration(labelText: _kind == 'refund' ? '退款到账户' : (_kind == 'income' ? '收入到账户' : '付款账户'), prefixIcon: const Icon(Icons.account_balance_wallet_outlined)),
                items: accts.map((a) => DropdownMenuItem(value: a.id, child: Text('${a.name} · ${subtypeLabel(a.subtype)}'))).toList(),
                onChanged: _saving ? null : (v) => setState(() => _accountId = v),
              ),
              const SizedBox(height: 12),
              DropdownButtonFormField<String>(
                initialValue: _categoryId,
                isExpanded: true,
                decoration: InputDecoration(labelText: _kind == 'income' ? '收入分类' : (_kind == 'refund' ? '原支出分类' : '支出分类'), prefixIcon: const Icon(Icons.sell_outlined)),
                items: cats.map((c) => DropdownMenuItem(value: c.id, child: Row(children: [CategoryBadge(name: c.name, kind: c.kind, size: 26), const SizedBox(width: 8), Text(c.name)]))).toList(),
                onChanged: _saving ? null : (v) => setState(() => _categoryId = v),
              ),
              const SizedBox(height: 12),
              TextField(controller: _payee, textInputAction: TextInputAction.next, decoration: InputDecoration(labelText: _kind == 'refund' ? '退款方（可选）' : '商户 / 对方（可选）', prefixIcon: const Icon(Icons.storefront_outlined))),
            ],
            const SizedBox(height: 12),
            TextField(controller: _note, maxLines: 2, decoration: const InputDecoration(labelText: '备注（可选）', prefixIcon: Icon(Icons.notes_rounded))),
            if (_error != null) ...[
              const SizedBox(height: 12),
              Text(_error!, style: const TextStyle(color: Color(0xFFDC2626), fontSize: 13, fontWeight: FontWeight.w600)),
            ],
            const SizedBox(height: 18),
            FilledButton(
              onPressed: _saving ? null : _save,
              style: FilledButton.styleFrom(backgroundColor: _kind == 'income' ? incomeColor : (_kind == 'transfer' ? scheme.primary : scheme.primary)),
              child: Padding(padding: const EdgeInsets.symmetric(vertical: 5), child: _saving ? const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white)) : Text(widget.txn == null ? '保存' : '保存修改', style: const TextStyle(fontSize: 16))),
            ),
            const SizedBox(height: 8),
            Text('数据加密传输至你的自托管服务器；金额以“分”为最小单位精确计算。', textAlign: TextAlign.center, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
          ]),
        ),
      ),
    );
  }
}
