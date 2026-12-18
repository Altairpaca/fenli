import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';

class LoansPage extends StatefulWidget {
  const LoansPage({super.key});
  @override
  State<LoansPage> createState() => _LoansPageState();
}

class _LoansPageState extends State<LoansPage> {
  Future<void> _createLoan(AppState app) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final counterparty = TextEditingController();
    final principal = TextEditingController();
    final rate = TextEditingController(text: '0');
    final note = TextEditingController();
    String direction = 'lending';
    String? accountId = app.assetAccounts.firstOrNull?.id;
    DateTime start = DateTime.now();
    DateTime? due;
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) {
        Future<void> pickDate(bool isDue) async {
          final now = DateTime.now();
          final picked = await showDatePicker(context: ctx, initialDate: isDue ? (due ?? start.add(const Duration(days: 30))) : start, firstDate: DateTime(now.year - 5), lastDate: DateTime(now.year + 20));
          if (picked != null) setState(() { if (isDue) { due = picked; } else { start = picked; } });
        }
        return AlertDialog(
          title: const Text('新增借贷'),
          content: SizedBox(width: 400, child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            SegmentedButton<String>(
              segments: const [ButtonSegment(value: 'lending', label: Text('借出（应收）'), icon: Icon(Icons.call_made_rounded, size: 16)), ButtonSegment(value: 'borrowing', label: Text('借入（应付）'), icon: Icon(Icons.call_received_rounded, size: 16))],
              selected: {direction}, onSelectionChanged: saving ? null : (v) => setState(() => direction = v.first), showSelectedIcon: false,
            ),
            const SizedBox(height: 12),
            TextField(controller: counterparty, decoration: const InputDecoration(labelText: '对方', hintText: '例如：张三 / 招商银行', prefixIcon: Icon(Icons.person_outline_rounded))),
            const SizedBox(height: 10),
            TextField(controller: principal, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: const InputDecoration(labelText: '本金', prefixText: '¥ ', hintText: '0.00', prefixIcon: Icon(Icons.payments_outlined))),
            const SizedBox(height: 10),
            DropdownButtonFormField<String>(
              initialValue: accountId,
              decoration: InputDecoration(labelText: direction == 'lending' ? '资金转出账户' : '资金转入账户', prefixIcon: const Icon(Icons.account_balance_wallet_outlined)),
              items: app.assetAccounts.map((a) => DropdownMenuItem(value: a.id, child: Text(a.name))).toList(),
              onChanged: saving ? null : (v) => setState(() => accountId = v),
            ),
            const SizedBox(height: 10),
            Row(children: [
              Expanded(child: OutlinedButton.icon(onPressed: saving ? null : () => pickDate(false), icon: const Icon(Icons.calendar_today_outlined, size: 16), label: Text('开始 ${dateStr(start)}'))),
              const SizedBox(width: 10),
              Expanded(child: OutlinedButton.icon(onPressed: saving ? null : () => pickDate(true), icon: const Icon(Icons.event_outlined, size: 16), label: Text(due == null ? '到期日（可选）' : '到期 ${dateStr(due!)}'))),
            ]),
            const SizedBox(height: 10),
            TextField(controller: rate, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: const InputDecoration(labelText: '年利率 %（可选，0 为无息）', prefixIcon: Icon(Icons.percent_rounded))),
            const SizedBox(height: 10),
            TextField(controller: note, decoration: const InputDecoration(labelText: '备注（可选）', prefixIcon: Icon(Icons.notes_rounded))),
            if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
          ]))),
          actions: [
            TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
            FilledButton(onPressed: saving ? null : () async {
              setState(() { saving = true; error = null; });
              try {
                if (counterparty.text.trim().isEmpty) throw const FormatException('请填写对方名称');
                final minor = parseAmountToMinor(principal.text, currency: currency);
                if (minor <= 0) throw const FormatException('本金必须大于 0');
                if (accountId == null) throw const FormatException('请选择资金账户');
                if (direction == 'lending' && app.assetAccounts.isEmpty) throw const FormatException('请先创建一个资产账户');
                final ratePercent = double.tryParse(rate.text.trim().isEmpty ? '0' : rate.text.trim()) ?? -1;
                if (ratePercent < 0) throw const FormatException('利率格式不正确');
                await app.addLoan({
                  'direction': direction, 'counterparty': counterparty.text.trim(), 'principal_minor': minor, 'account_id': accountId,
                  'start_date': dateStr(start), if (due != null) 'due_date': dateStr(due!), 'interest_rate_bps': (ratePercent * 100).round(),
                  if (note.text.trim().isNotEmpty) 'note': note.text.trim(),
                });
                if (ctx.mounted) Navigator.pop(ctx);
                if (mounted) showToast(context, '借贷已记录');
              } on FormatException catch (e) {
                setState(() { saving = false; error = e.message; });
              } on ApiException catch (e) {
                setState(() { saving = false; error = e.message; });
              } catch (e) {
                setState(() { saving = false; error = e.toString(); });
              }
            }, child: const Text('保存')),
          ],
        );
      }),
    );
    counterparty.dispose(); principal.dispose(); rate.dispose(); note.dispose();
  }

  Future<void> _openLoan(AppState app, Loan loan, {bool openRepay = false}) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final result = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (ctx) => Padding(padding: const EdgeInsets.fromLTRB(22, 0, 22, 24), child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          StatusPill(label: loan.isLending ? '借出 · 应收' : '借入 · 应付', color: loan.isLending ? seedColor : accentColor, icon: loan.isLending ? Icons.call_made_rounded : Icons.call_received_rounded),
          const SizedBox(width: 8),
          if (loan.isOverdue) const StatusPill(label: '已逾期', color: expenseColor),
          if (loan.status == 'settled') const StatusPill(label: '已结清', color: incomeColor),
          const Spacer(),
          IconButton(onPressed: () => Navigator.pop(ctx), icon: const Icon(Icons.close_rounded)),
        ]),
        const SizedBox(height: 12),
        Text(loan.counterparty, style: const TextStyle(fontSize: 24, fontWeight: FontWeight.w800)),
        const SizedBox(height: 4),
        Text('剩余本金 ${formatMinor(loan.outstandingPrincipalMinor, currency: currency)} · 本金 ${formatMinor(loan.principalMinor, currency: currency)}', style: TextStyle(fontSize: 13.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
        const SizedBox(height: 16),
        AppCard(padding: const EdgeInsets.all(16), child: Column(children: [
          _InfoRow(label: '已还本金', value: formatMinor(loan.repaidPrincipalMinor, currency: currency)),
          _InfoRow(label: '已付利息', value: formatMinor(loan.repaidInterestMinor, currency: currency)),
          _InfoRow(label: '年利率', value: '${(loan.interestRateBps / 100).toStringAsFixed(2)}%'),
          _InfoRow(label: '开始日期', value: loan.startDate),
          if (loan.dueDate != null) _InfoRow(label: '到期日', value: loan.dueDate!),
          if ((loan.note ?? '').isNotEmpty) _InfoRow(label: '备注', value: loan.note!),
        ])),
        const SizedBox(height: 16),
        const Text('还款记录', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w800)),
        const SizedBox(height: 8),
        if (loan.repayments.isEmpty) Padding(padding: const EdgeInsets.symmetric(vertical: 12), child: Text('暂无还款记录', style: TextStyle(color: Theme.of(ctx).colorScheme.onSurfaceVariant, fontSize: 13)))
        else AppCard(padding: const EdgeInsets.all(14), child: Column(children: [
          for (var i = 0; i < loan.repayments.length; i++) Padding(padding: EdgeInsets.only(top: i == 0 ? 0 : 10, bottom: 2), child: Row(children: [
            Icon(Icons.check_circle_outline_rounded, size: 17, color: incomeColor),
            const SizedBox(width: 8),
            Expanded(child: Text('${loan.repayments[i].occurredOn}${(loan.repayments[i].note ?? '').isEmpty ? '' : ' · ${loan.repayments[i].note}'}', style: const TextStyle(fontSize: 13))),
            Text('本金 ${formatMinor(loan.repayments[i].principalMinor, currency: currency)} + 息 ${formatMinor(loan.repayments[i].interestMinor, currency: currency)}', style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600)),
          ])),
        ])),
        const SizedBox(height: 18),
        if (app.canEdit && loan.status == 'active' && loan.outstandingPrincipalMinor > 0)
          FilledButton.icon(onPressed: () => Navigator.pop(ctx, 'repay'), icon: const Icon(Icons.payments_outlined), label: const Text('登记还款')),
        if (!app.canEdit) Padding(padding: const EdgeInsets.only(top: 8), child: Text('当前角色无法登记还款', textAlign: TextAlign.center, style: TextStyle(fontSize: 12, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
      ]))),
    );
    if (result == 'repay' && mounted) {
      await _repayLoan(app, loan);
    }
    if (openRepay && mounted) await _repayLoan(app, loan);
  }

  Future<void> _repayLoan(AppState app, Loan loan) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final principal = TextEditingController(text: formatMinor(loan.outstandingPrincipalMinor, currency: currency, symbol: false).replaceAll(',', ''));
    final interest = TextEditingController();
    String? accountId = app.assetAccounts.where((a) => a.id == loan.accountId).firstOrNull?.id ?? app.assetAccounts.firstOrNull?.id;
    DateTime date = DateTime.now();
    final note = TextEditingController();
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: Text(loan.isLending ? '登记收款（还款）' : '登记还款'),
        content: SizedBox(width: 380, child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text('${loan.counterparty} · 剩余本金 ${formatMinor(loan.outstandingPrincipalMinor, currency: currency)}', style: TextStyle(fontSize: 12.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: accountId,
            decoration: InputDecoration(labelText: loan.isLending ? '收款账户' : '付款账户', prefixIcon: const Icon(Icons.account_balance_wallet_outlined)),
            items: app.assetAccounts.map((a) => DropdownMenuItem(value: a.id, child: Text(a.name))).toList(),
            onChanged: saving ? null : (v) => setState(() => accountId = v),
          ),
          const SizedBox(height: 10),
          TextField(controller: principal, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: const InputDecoration(labelText: '偿还本金', prefixText: '¥ ')),
          const SizedBox(height: 10),
          TextField(controller: interest, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: const InputDecoration(labelText: '利息（可选）', prefixText: '¥ ', hintText: '0.00')),
          const SizedBox(height: 10),
          TextField(controller: note, decoration: const InputDecoration(labelText: '备注（可选）')),
          const SizedBox(height: 10),
          OutlinedButton.icon(onPressed: saving ? null : () async {
            final picked = await showDatePicker(context: ctx, initialDate: date, firstDate: DateTime(2000), lastDate: DateTime(2100));
            if (picked != null) setState(() => date = picked);
          }, icon: const Icon(Icons.calendar_today_outlined, size: 16), label: Text('日期：${dateStr(date)}')),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ]))),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (accountId == null) throw const FormatException('请选择账户');
              final p = parseAmountToMinor(principal.text.trim().isEmpty ? '0' : principal.text, currency: currency);
              final i = parseAmountToMinor(interest.text.trim().isEmpty ? '0' : interest.text, currency: currency);
              if (p < 0 || i < 0) throw const FormatException('金额不能为负数');
              if (p == 0 && i == 0) throw const FormatException('本金和利息不能同时为 0');
              await app.repayLoan(loan.id, {'account_id': accountId, 'principal_minor': p, 'interest_minor': i, 'occurred_on': dateStr(date), 'note': note.text.trim().isEmpty ? null : note.text.trim()});
              if (ctx.mounted) Navigator.pop(ctx);
              if (mounted) showToast(context, '还款已登记');
            } on FormatException catch (e) {
              setState(() { saving = false; error = e.message; });
            } on ApiException catch (e) {
              setState(() { saving = false; error = e.message; });
            } catch (e) {
              setState(() { saving = false; error = e.toString(); });
            }
          }, child: const Text('保存')),
        ],
      )),
    );
    principal.dispose(); interest.dispose(); note.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final lending = app.loans.where((l) => l.isLending).toList();
    final borrowing = app.loans.where((l) => !l.isLending).toList();
    final receivable = lending.where((l) => l.status == 'active').fold<int>(0, (a, l) => a + l.outstandingPrincipalMinor);
    final payable = borrowing.where((l) => l.status == 'active').fold<int>(0, (a, l) => a + l.outstandingPrincipalMinor);
    return Scaffold(
      appBar: PreferredSize(preferredSize: const Size.fromHeight(68), child: PageHeader(title: '借贷', subtitle: '借出、借入与还款记录', actions: [
        if (app.canEdit) IconButton(onPressed: () => _createLoan(app), tooltip: '新增借贷', icon: const Icon(Icons.add_rounded), style: IconButton.styleFrom(backgroundColor: scheme.primary, foregroundColor: Colors.white)),
      ])),
      body: RefreshIndicator(
        onRefresh: () => app.reload(),
        child: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
          Row(children: [
            Expanded(child: AppCard(padding: const EdgeInsets.all(16), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [const Icon(Icons.call_made_rounded, size: 16, color: seedColor), const SizedBox(width: 6), Text('待收回（应收）', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
              const SizedBox(height: 8),
              Text(formatMinor(receivable, currency: currency), style: const TextStyle(fontSize: 21, fontWeight: FontWeight.w800, color: seedColor)),
              Text('${lending.where((l) => l.status == 'active').length} 笔进行中', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
            ]))),
            const SizedBox(width: 12),
            Expanded(child: AppCard(padding: const EdgeInsets.all(16), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [const Icon(Icons.call_received_rounded, size: 16, color: accentColor), const SizedBox(width: 6), Text('待偿还（应付）', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
              const SizedBox(height: 8),
              Text(formatMinor(payable, currency: currency), style: const TextStyle(fontSize: 21, fontWeight: FontWeight.w800, color: accentColor)),
              Text('${borrowing.where((l) => l.status == 'active').length} 笔进行中', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
            ]))),
          ]),
          const SizedBox(height: 18),
          if (app.loans.isEmpty)
            EmptyState(icon: Icons.handshake_outlined, title: '还没有借贷记录', subtitle: '借出会自动记入应收款，借入记入应付款；每笔还款都会生成复式分录与报表校验', actionLabel: app.canEdit ? '新增借贷' : null, onAction: app.canEdit ? () => _createLoan(app) : null)
          else ...[
            if (lending.isNotEmpty) ...[
              const SectionTitle(title: '借出 · 应收'),
              for (final loan in lending) Padding(padding: const EdgeInsets.only(bottom: 10), child: _LoanCard(loan: loan, currency: currency, onTap: () => _openLoan(app, loan))),
              const SizedBox(height: 8),
            ],
            if (borrowing.isNotEmpty) ...[
              const SectionTitle(title: '借入 · 应付'),
              for (final loan in borrowing) Padding(padding: const EdgeInsets.only(bottom: 10), child: _LoanCard(loan: loan, currency: currency, onTap: () => _openLoan(app, loan))),
            ],
            Center(child: Text('借贷资金账户必须是资产账户；利息自动计入「利息收入/利息支出」系统分类。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
          ],
        ]),
      ),
    );
  }
}

class _LoanCard extends StatelessWidget {
  final Loan loan;
  final String currency;
  final VoidCallback onTap;
  const _LoanCard({required this.loan, required this.currency, required this.onTap});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color = loan.isLending ? seedColor : accentColor;
    final ratio = loan.principalMinor <= 0 ? 0.0 : loan.repaidPrincipalMinor / loan.principalMinor;
    return AppCard(onTap: onTap, padding: const EdgeInsets.all(16), child: Column(children: [
      Row(children: [
        Container(width: 42, height: 42, decoration: BoxDecoration(color: color.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(13)), child: Icon(loan.isLending ? Icons.call_made_rounded : Icons.call_received_rounded, color: color)),
        const SizedBox(width: 12),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Flexible(child: Text(loan.counterparty, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 15.5, fontWeight: FontWeight.w800))),
            const SizedBox(width: 6),
            if (loan.isOverdue) const StatusPill(label: '逾期', color: expenseColor),
            if (loan.status == 'settled') const StatusPill(label: '已结清', color: incomeColor),
          ]),
          const SizedBox(height: 3),
          Text('${loan.startDate}${loan.dueDate == null ? '' : ' 至 ${loan.dueDate}'} · 年利率 ${(loan.interestRateBps / 100).toStringAsFixed(2)}%', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
        ])),
        Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
          Text(formatMinor(loan.outstandingPrincipalMinor, currency: currency), style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800, color: loan.status == 'settled' ? scheme.onSurfaceVariant : scheme.onSurface)),
          Text(loan.status == 'active' ? '剩余本金' : loanStatusLabel(loan.status), style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
        ]),
      ]),
      const SizedBox(height: 12),
      Row(children: [
        Expanded(child: ClipRRect(borderRadius: BorderRadius.circular(99), child: LinearProgressIndicator(value: ratio.clamp(0.0, 1.0), minHeight: 5, backgroundColor: scheme.outlineVariant.withValues(alpha: 0.3), color: color))),
        const SizedBox(width: 10),
        Text('已还本金 ${formatMinor(loan.repaidPrincipalMinor, currency: currency)}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
      ]),
    ]));
  }
}

class _InfoRow extends StatelessWidget {
  final String label, value;
  const _InfoRow({required this.label, required this.value});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
      Text(label, style: TextStyle(fontSize: 13, color: scheme.onSurfaceVariant)),
      Flexible(child: Text(value, textAlign: TextAlign.right, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600))),
    ]));
  }
}
