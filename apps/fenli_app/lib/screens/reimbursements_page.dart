import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';

class ReimbursementsPage extends StatefulWidget {
  const ReimbursementsPage({super.key});
  @override
  State<ReimbursementsPage> createState() => _ReimbursementsPageState();
}

Color _statusColor(String status) => switch (status) {
  'pending' => accentColor, 'approved' => const Color(0xFF2563EB), 'partially_paid' => const Color(0xFF7C3AED),
  'paid' => incomeColor, 'rejected' => expenseColor, _ => Colors.grey,
};

class _ReimbursementsPageState extends State<ReimbursementsPage> {
  Future<void> _create(AppState app) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final title = TextEditingController();
    final amount = TextEditingController();
    final note = TextEditingController();
    final expenses = app.txns.where((t) => t.kind == 'expense' && !t.isVoided).toList();
    Txn? selected = expenses.firstOrNull;
    if (selected != null) {
      amount.text = formatMinor(selected.displayAmountMinor, currency: currency, symbol: false).replaceAll(',', '');
    }
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: const Text('新建报销单'),
        content: SizedBox(width: 400, child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          TextField(controller: title, autofocus: true, decoration: const InputDecoration(labelText: '标题', hintText: '例如：11 月差旅餐费')),
          const SizedBox(height: 10),
          if (expenses.isEmpty) Container(padding: const EdgeInsets.all(12), decoration: BoxDecoration(color: accentColor.withValues(alpha: 0.1), borderRadius: BorderRadius.circular(12)), child: const Text('还没有可报销的支出交易，请先记一笔“支出”。', style: TextStyle(fontSize: 12.5)))
          else ...[
            DropdownButtonFormField<String>(
              initialValue: selected?.id,
              isExpanded: true,
              decoration: const InputDecoration(labelText: '关联支出交易'),
              items: expenses.take(80).map((t) => DropdownMenuItem(value: t.id, child: Text('${t.occurredOn} · ${t.payee ?? app.categoryName(t.categoryId)} · ${formatMinor(t.displayAmountMinor, currency: currency)}', overflow: TextOverflow.ellipsis))).toList(),
              onChanged: saving ? null : (v) {
                setState(() {
                  selected = expenses.where((t) => t.id == v).firstOrNull;
                  if (selected != null) amount.text = formatMinor(selected!.displayAmountMinor, currency: currency, symbol: false).replaceAll(',', '');
                });
              },
            ),
            const SizedBox(height: 10),
            TextField(controller: amount, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: InputDecoration(labelText: '报销金额', prefixText: '¥ ', helperText: selected == null ? null : '原支出 ${formatMinor(selected!.displayAmountMinor, currency: currency)}，支持部分报销')),
          ],
          const SizedBox(height: 10),
          TextField(controller: note, decoration: const InputDecoration(labelText: '备注（可选）')),
          if (_showRoleHint(app)) Padding(padding: const EdgeInsets.only(top: 10), child: Text('共享账本：提交后需由审批人/管理员批准才会冲减支出；个人账本会自动批准。', style: TextStyle(fontSize: 12, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ]))),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (title.text.trim().isEmpty) throw const FormatException('请填写标题');
              if (selected == null) throw const FormatException('请选择一笔支出交易');
              final minor = parseAmountToMinor(amount.text, currency: currency);
              if (minor <= 0) throw const FormatException('报销金额必须大于 0');
              await app.addReimbursement({'title': title.text.trim(), 'items': [{'transaction_id': selected!.id, 'amount_minor': minor}], if (note.text.trim().isNotEmpty) 'note': note.text.trim()});
              if (ctx.mounted) Navigator.pop(ctx);
              if (mounted) showToast(context, '报销单已创建');
            } on FormatException catch (e) {
              setState(() { saving = false; error = e.message; });
            } on ApiException catch (e) {
              setState(() { saving = false; error = e.message; });
            } catch (e) {
              setState(() { saving = false; error = e.toString(); });
            }
          }, child: const Text('提交')),
        ],
      )),
    );
    title.dispose(); amount.dispose(); note.dispose();
  }

  bool _showRoleHint(AppState app) => app.members.length > 1;

  Future<void> _payout(AppState app, Reimbursement r) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final amount = TextEditingController(text: formatMinor(r.remainingMinor, currency: currency, symbol: false).replaceAll(',', ''));
    final note = TextEditingController();
    String? accountId = app.assetAccounts.firstOrNull?.id;
    DateTime date = DateTime.now();
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: const Text('登记报销到账'),
        content: SizedBox(width: 380, child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text('${r.title} · 待报销 ${formatMinor(r.remainingMinor, currency: currency)}', style: TextStyle(fontSize: 12.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: accountId,
            decoration: const InputDecoration(labelText: '到账账户', prefixIcon: Icon(Icons.account_balance_wallet_outlined)),
            items: app.assetAccounts.map((a) => DropdownMenuItem(value: a.id, child: Text(a.name))).toList(),
            onChanged: saving ? null : (v) => setState(() => accountId = v),
          ),
          const SizedBox(height: 10),
          TextField(controller: amount, keyboardType: const TextInputType.numberWithOptions(decimal: true), decoration: const InputDecoration(labelText: '到账金额', prefixText: '¥ ')),
          const SizedBox(height: 10),
          TextField(controller: note, decoration: const InputDecoration(labelText: '备注（可选）')),
          const SizedBox(height: 10),
          OutlinedButton.icon(onPressed: saving ? null : () async {
            final picked = await showDatePicker(context: ctx, initialDate: date, firstDate: DateTime(2000), lastDate: DateTime(2100));
            if (picked != null) setState(() => date = picked);
          }, icon: const Icon(Icons.calendar_today_outlined, size: 16), label: Text('到账日期：${dateStr(date)}')),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ]))),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (accountId == null) throw const FormatException('请选择到账账户');
              final minor = parseAmountToMinor(amount.text, currency: currency);
              if (minor <= 0) throw const FormatException('到账金额必须大于 0');
              await app.payoutReimbursement(r.id, {'account_id': accountId, 'amount_minor': minor, 'occurred_on': dateStr(date), 'note': note.text.trim().isEmpty ? null : note.text.trim()});
              if (ctx.mounted) Navigator.pop(ctx);
              if (mounted) showToast(context, '到账已登记');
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
    amount.dispose(); note.dispose();
  }

  Future<void> _open(AppState app, Reimbursement r) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final action = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (ctx) => AppScope(state: app, child: Builder(builder: (ctx) {
        final app = AppScope.of(ctx);
        final fresh = app.reimbursements.where((x) => x.id == r.id).firstOrNull ?? r;
        return Padding(padding: const EdgeInsets.fromLTRB(22, 0, 22, 24), child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            StatusPill(label: reimbStatusLabel(fresh.status), color: _statusColor(fresh.status)),
            const Spacer(),
            IconButton(onPressed: () => Navigator.pop(ctx), icon: const Icon(Icons.close_rounded)),
          ]),
          const SizedBox(height: 8),
          Text(fresh.title, style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800)),
          if ((fresh.note ?? '').isNotEmpty) Padding(padding: const EdgeInsets.only(top: 4), child: Text(fresh.note!, style: TextStyle(fontSize: 13, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
          const SizedBox(height: 14),
          Row(children: [
            Expanded(child: _MoneyBox(label: '报销总额', value: formatMinor(fresh.totalMinor, currency: currency), color: seedColor)),
            const SizedBox(width: 10),
            Expanded(child: _MoneyBox(label: '已到账', value: formatMinor(fresh.paidMinor, currency: currency), color: incomeColor)),
            const SizedBox(width: 10),
            Expanded(child: _MoneyBox(label: '待报销', value: formatMinor(fresh.remainingMinor, currency: currency), color: accentColor)),
          ]),
          const SizedBox(height: 16),
          const Text('报销明细', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w800)),
          const SizedBox(height: 8),
          AppCard(padding: const EdgeInsets.all(14), child: Column(children: [
            for (var i = 0; i < fresh.items.length; i++) Padding(padding: EdgeInsets.only(top: i == 0 ? 0 : 8), child: Row(children: [
              CategoryBadge(name: fresh.items[i].categoryName ?? '支出', size: 34),
              const SizedBox(width: 10),
              Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(fresh.items[i].payee ?? '支出交易', style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5)),
                Text('${fresh.items[i].categoryName ?? ''}${fresh.items[i].occurredOn == null ? '' : ' · ${fresh.items[i].occurredOn}'}', style: TextStyle(fontSize: 11.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
              ])),
              Text(formatMinor(fresh.items[i].amountMinor, currency: currency), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5)),
            ])),
          ])),
          if (fresh.payouts.isNotEmpty) ...[
            const SizedBox(height: 14),
            const Text('到账记录', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w800)),
            const SizedBox(height: 8),
            AppCard(padding: const EdgeInsets.all(14), child: Column(children: [
              for (final p in fresh.payouts) Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: Row(children: [
                const Icon(Icons.check_circle_outline_rounded, size: 16, color: incomeColor),
                const SizedBox(width: 8),
                Expanded(child: Text('${p.occurredOn} 到账 ${app.accountName(p.accountId)}', style: const TextStyle(fontSize: 13))),
                Text(formatMinor(p.amountMinor, currency: currency), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
              ])),
            ])),
          ],
          const SizedBox(height: 18),
          if (fresh.status == 'pending' && app.canApprove) Row(children: [
            Expanded(child: OutlinedButton(onPressed: () => Navigator.pop(ctx, 'reject'), style: OutlinedButton.styleFrom(foregroundColor: expenseColor), child: const Text('驳回'))),
            const SizedBox(width: 10),
            Expanded(child: FilledButton(onPressed: () => Navigator.pop(ctx, 'approve'), child: const Text('批准报销'))),
          ]),
          if (fresh.status == 'pending' && !app.canApprove) Padding(padding: const EdgeInsets.only(top: 4), child: Text('等待审批人批准。审批通过后，报销金额会冲减原支出分类，不计为收入。', textAlign: TextAlign.center, style: TextStyle(fontSize: 12.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
          if (const ['approved', 'partially_paid'].contains(fresh.status) && app.canEdit)
            FilledButton.icon(onPressed: () => Navigator.pop(ctx, 'payout'), icon: const Icon(Icons.payments_outlined), label: Text('登记到账（待报销 ${formatMinor(fresh.remainingMinor, currency: currency)}）')),
          if (const ['approved', 'partially_paid'].contains(fresh.status) && !app.canEdit) Padding(padding: const EdgeInsets.only(top: 4), child: Text('当前角色无法登记到账，请联系记账员/管理员。', textAlign: TextAlign.center, style: TextStyle(fontSize: 12.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
          if (fresh.status == 'rejected') Padding(padding: const EdgeInsets.only(top: 4), child: Text('该报销单已被驳回，不会影响账本。', textAlign: TextAlign.center, style: TextStyle(fontSize: 12.5, color: expenseColor))),
        ])));
      })),
    );
    if (!mounted || action == null) return;
    try {
      if (action == 'approve') { await app.approveReimbursement(r.id); if (mounted) showToast(context, '报销已批准，支出已冲减'); }
      else if (action == 'reject') { final ok = await confirmDialog(context, title: '驳回报销单？', message: '驳回后报销单不会影响账本，原支出保持不变。', destructive: true, confirmLabel: '驳回'); if (ok) { await app.rejectReimbursement(r.id); if (mounted) showToast(context, '已驳回'); } }
      else if (action == 'payout') { await _payout(app, app.reimbursements.where((x) => x.id == r.id).firstOrNull ?? r); }
    } on ApiException catch (e) {
      if (mounted) showToast(context, e.message, error: true);
    }
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final pending = app.reimbursements.where((r) => r.status == 'pending').toList();
    final open = app.reimbursements.where((r) => const ['approved', 'partially_paid'].contains(r.status) || r.status == 'pending').toList();
    final pendingTotal = pending.fold<int>(0, (a, r) => a + r.totalMinor);
    final unpaidTotal = open.fold<int>(0, (a, r) => a + r.remainingMinor);
    return Scaffold(
      appBar: PreferredSize(preferredSize: const Size.fromHeight(68), child: PageHeader(title: '报销', subtitle: '垫付、审批与到账跟踪', actions: [
        if (app.canEdit) IconButton(onPressed: () => _create(app), tooltip: '新建报销单', icon: const Icon(Icons.add_rounded), style: IconButton.styleFrom(backgroundColor: scheme.primary, foregroundColor: Colors.white)),
      ])),
      body: RefreshIndicator(
        onRefresh: () => app.reload(),
        child: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
          Row(children: [
            Expanded(child: AppCard(padding: const EdgeInsets.all(16), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [Icon(Icons.hourglass_top_rounded, size: 16, color: accentColor), const SizedBox(width: 6), Text('待审批', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
              const SizedBox(height: 8),
              Text(formatMinor(pendingTotal, currency: currency), style: const TextStyle(fontSize: 21, fontWeight: FontWeight.w800, color: accentColor)),
              Text('${pending.length} 张待处理', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
            ]))),
            const SizedBox(width: 12),
            Expanded(child: AppCard(padding: const EdgeInsets.all(16), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [Icon(Icons.receipt_long_outlined, size: 16, color: seedColor), const SizedBox(width: 6), Text('待报销金额', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
              const SizedBox(height: 8),
              Text(formatMinor(unpaidTotal, currency: currency), style: const TextStyle(fontSize: 21, fontWeight: FontWeight.w800, color: seedColor)),
              Text('批准后冲减原支出，不计收入', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
            ]))),
          ]),
          const SizedBox(height: 18),
          if (app.reimbursements.isEmpty)
            EmptyState(icon: Icons.receipt_long_outlined, title: '还没有报销单', subtitle: '把垫付的支出关联进来，批准后自动冲减支出；支持部分报销和分次到账', actionLabel: app.canEdit ? '新建报销单' : null, onAction: app.canEdit ? () => _create(app) : null)
          else ...[
            Row(children: [const Text('全部报销单', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)), const Spacer(), Text('共 ${app.reimbursements.length} 张', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant))]),
            const SizedBox(height: 8),
            for (final r in app.reimbursements) Padding(padding: const EdgeInsets.only(bottom: 10), child: _ReimbCard(r: r, currency: currency, onTap: () => _open(app, r))),
            const SizedBox(height: 6),
            Center(child: Text('报销确认会生成「报销应收」资产与费用冲减分录；到账冲减应收，不计为收入。', textAlign: TextAlign.center, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
          ],
        ]),
      ),
    );
  }
}

class _MoneyBox extends StatelessWidget {
  final String label, value;
  final Color color;
  const _MoneyBox({required this.label, required this.value, required this.color});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return AppCard(padding: const EdgeInsets.all(12), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(label, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
      const SizedBox(height: 5),
      FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Text(value, style: TextStyle(fontWeight: FontWeight.w800, fontSize: 14.5, color: color))),
    ]));
  }
}

class _ReimbCard extends StatelessWidget {
  final Reimbursement r;
  final String currency;
  final VoidCallback onTap;
  const _ReimbCard({required this.r, required this.currency, required this.onTap});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color = _statusColor(r.status);
    final progress = r.totalMinor <= 0 ? 0.0 : r.paidMinor / r.totalMinor;
    return AppCard(onTap: onTap, padding: const EdgeInsets.all(16), child: Column(children: [
      Row(children: [
        Container(width: 42, height: 42, decoration: BoxDecoration(color: color.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(13)), child: Icon(Icons.receipt_long_rounded, color: color)),
        const SizedBox(width: 12),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(r.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 15.5, fontWeight: FontWeight.w800)),
          const SizedBox(height: 3),
          Text('${r.items.length} 条明细 · 总额 ${formatMinor(r.totalMinor, currency: currency)}', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
        ])),
        Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
          StatusPill(label: reimbStatusLabel(r.status), color: color),
          const SizedBox(height: 4),
          Text('待报销 ${formatMinor(r.remainingMinor, currency: currency)}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600)),
        ]),
      ]),
      const SizedBox(height: 12),
      ClipRRect(borderRadius: BorderRadius.circular(99), child: LinearProgressIndicator(value: progress.clamp(0.0, 1.0), minHeight: 5, backgroundColor: scheme.outlineVariant.withValues(alpha: 0.3), color: color)),
    ]));
  }
}
