import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';
import 'transaction_sheet.dart';

bool _isIncomeLike(Txn t) => const ['income', 'refund', 'loan_borrow', 'reimbursement_payout'].contains(t.kind);
bool _isNeutral(Txn t) => const ['transfer', 'loan_repayment', 'reimbursement_claim', 'reimbursement_reversal'].contains(t.kind);

class TransactionsPage extends StatefulWidget {
  const TransactionsPage({super.key});
  @override
  State<TransactionsPage> createState() => _TransactionsPageState();
}

class _TransactionsPageState extends State<TransactionsPage> {
  String _filter = 'all';
  String _query = '';
  final _search = TextEditingController();

  @override
  void dispose() { _search.dispose(); super.dispose(); }

  bool _matches(AppState app, Txn t) {
    if (_filter == 'other') return !const ['expense', 'income', 'transfer'].contains(t.kind);
    if (_filter != 'all' && t.kind != _filter) return false;
    final q = _query.trim().toLowerCase();
    if (q.isEmpty) return true;
    final hay = '${txnTitle(app, t)} ${txnSubtitle(app, t)} ${t.payee ?? ''} ${t.note ?? ''}'.toLowerCase();
    return hay.contains(q);
  }

  Future<void> _openTxn(AppState app, Txn t) async {
    if (app.canEdit && t.isSimple) {
      final action = await showModalBottomSheet<String>(
        context: context,
        builder: (ctx) => SafeArea(child: Padding(padding: const EdgeInsets.fromLTRB(20, 4, 20, 16), child: Column(mainAxisSize: MainAxisSize.min, children: [
          ListTile(leading: const Icon(Icons.edit_outlined), title: const Text('编辑交易'), onTap: () => Navigator.pop(ctx, 'edit')),
          ListTile(leading: const Icon(Icons.delete_outline_rounded, color: Color(0xFFDC2626)), title: const Text('作废交易', style: TextStyle(color: Color(0xFFDC2626))), onTap: () => Navigator.pop(ctx, 'delete')),
          const SizedBox(height: 4),
          OutlinedButton(onPressed: () => Navigator.pop(ctx), child: const Text('取消')),
        ]))),
      );
      if (!mounted || action == null) return;
      if (action == 'edit') {
        await showTransactionSheet(context, txn: t);
      } else if (action == 'delete') {
        final ok = await confirmDialog(context, title: '作废这笔交易？', message: '作废后该交易不再计入余额与报表，但审计日志会保留记录。', confirmLabel: '确认作废', destructive: true);
        if (!ok || !mounted) return;
        try {
          await app.deleteTransaction(t.id);
          if (mounted) showToast(context, '交易已作废');
        } on ApiException catch (e) {
          if (mounted) showToast(context, e.message, error: true);
        }
      }
    } else {
      showDialog<void>(context: context, builder: (ctx) => AlertDialog(
        title: Text(kindLabel(t.kind)),
        content: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text('金额：${formatMinor(t.displayAmountMinor, currency: app.ledger?.baseCurrency ?? 'CNY')}'),
          const SizedBox(height: 6),
          Text('日期：${t.occurredOn}'),
          if ((t.payee ?? '').isNotEmpty) ...[const SizedBox(height: 6), Text('对方：${t.payee}')],
          if ((t.note ?? '').isNotEmpty) ...[const SizedBox(height: 6), Text('备注：${t.note}')],
          const SizedBox(height: 10),
          Text(t.isSystemLinked ? '这是由借贷或报销流程生成的系统交易，请在对应模块中查看或处理。' : '当前角色为只读/审计/审批，无法编辑交易。', style: const TextStyle(fontSize: 12.5, color: Colors.grey)),
        ]),
        actions: [TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('知道了'))],
      ));
    }
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final filtered = app.txns.where((t) => _matches(app, t)).toList()..sort((a, b) {
      final byDate = b.occurredOn.compareTo(a.occurredOn);
      if (byDate != 0) return byDate;
      return b.id.compareTo(a.id);
    });
    final grouped = <String, List<Txn>>{};
    for (final t in filtered) { grouped.putIfAbsent(t.occurredOn, () => []).add(t); }
    final hasFilter = _filter != 'all' || _query.trim().isNotEmpty;
    final s = app.summary;
    return Scaffold(
      backgroundColor: Colors.transparent,
      body: CustomScrollView(slivers: [
        SliverToBoxAdapter(child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 12, 20, 0),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [
              Expanded(child: Text('账单明细', style: TextStyle(fontSize: 24, fontWeight: FontWeight.w800, color: scheme.onSurface, letterSpacing: -0.3))),
              MonthSwitcher(month: app.month, onPrev: () => app.changeMonth(-1), onNext: () => app.changeMonth(1)),
            ]),
            const SizedBox(height: 4),
            if (s != null) Padding(padding: const EdgeInsets.only(left: 2, bottom: 12), child: Row(children: [
              _MiniStat(label: '本月支出', value: formatMinor(s.expenseMinor, currency: s.baseCurrency), color: scheme.onSurface),
              const SizedBox(width: 16),
              _MiniStat(label: '本月收入', value: formatMinor(s.incomeMinor, currency: s.baseCurrency), color: incomeColor),
              const SizedBox(width: 16),
              _MiniStat(label: '结余', value: formatMinor(s.netMinor, currency: s.baseCurrency), color: s.netMinor >= 0 ? scheme.primary : expenseColor),
            ])),
            TextField(
              controller: _search,
              onChanged: (v) => setState(() => _query = v),
              decoration: InputDecoration(
                hintText: '搜索商户、备注或分类', prefixIcon: const Icon(Icons.search_rounded),
                suffixIcon: _query.isEmpty ? null : IconButton(icon: const Icon(Icons.close_rounded), onPressed: () { _search.clear(); setState(() => _query = ''); }),
                isDense: true,
              ),
            ),
            const SizedBox(height: 10),
            SingleChildScrollView(scrollDirection: Axis.horizontal, child: Row(children: [
              for (final entry in const [['all', '全部'], ['expense', '支出'], ['income', '收入'], ['transfer', '转账'], ['refund', '退款'], ['other', '其他']])
                Padding(padding: const EdgeInsets.only(right: 8), child: ChoiceChip(
                  label: Text(entry[1]),
                  selected: _filter == entry[0],
                  onSelected: (_) => setState(() => _filter = entry[0]),
                )),
            ])),
            const SizedBox(height: 12),
          ]),
        )),
        if (filtered.isEmpty)
          SliverFillRemaining(hasScrollBody: false, child: EmptyState(
            icon: hasFilter ? Icons.search_off_rounded : Icons.receipt_long_rounded,
            title: hasFilter ? '没有找到匹配的交易' : '本月还没有记账',
            subtitle: hasFilter ? '换个关键词或筛选条件试试' : '点击下方“记一笔”，开始记录第一笔收支',
            actionLabel: hasFilter ? '清除筛选' : null,
            onAction: hasFilter ? () { _search.clear(); setState(() { _filter = 'all'; _query = ''; }); } : null,
          ))
        else
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 110),
            sliver: SliverList.builder(
              itemCount: grouped.length,
              itemBuilder: (context, gi) {
                final date = grouped.keys.elementAt(gi);
                final items = grouped[date]!;
                final dayExpense = items.where((t) => !_isIncomeLike(t) && !_isNeutral(t)).fold<int>(0, (a, t) => a + t.displayAmountMinor);
                final dayIncome = items.where(_isIncomeLike).fold<int>(0, (a, t) => a + t.displayAmountMinor);
                return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  Padding(
                    padding: const EdgeInsets.fromLTRB(4, 8, 4, 8),
                    child: Row(children: [
                      Text(relativeDateLabel(date), style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w800)),
                      const SizedBox(width: 8),
                      Text(compactDateLabel(date), style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
                      const Spacer(),
                      if (dayExpense > 0) Text('支 ${formatMinor(dayExpense, currency: app.ledger?.baseCurrency ?? 'CNY')}', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
                      if (dayIncome > 0) Padding(padding: const EdgeInsets.only(left: 8), child: Text('收 ${formatMinor(dayIncome, currency: app.ledger?.baseCurrency ?? 'CNY')}', style: const TextStyle(fontSize: 12, color: incomeColor))),
                    ]),
                  ),
                  AppCard(
                    padding: const EdgeInsets.symmetric(vertical: 4, horizontal: 4),
                    child: Column(children: [
                      for (var i = 0; i < items.length; i++) ...[
                        if (i > 0) Divider(indent: 64, endIndent: 12, color: scheme.outlineVariant.withValues(alpha: 0.35)),
                        _TxnTile(app: app, txn: items[i], incomeLike: _isIncomeLike(items[i]), neutral: _isNeutral(items[i]), onTap: () => _openTxn(app, items[i])),
                      ],
                    ]),
                  ),
                  const SizedBox(height: 8),
                ]);
              },
            ),
          ),
      ]),
    );
  }
}

class _MiniStat extends StatelessWidget {
  final String label;
  final String value;
  final Color color;
  const _MiniStat({required this.label, required this.value, required this.color});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
      Text(label, style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant)),
      const SizedBox(height: 1),
      Text(value, style: TextStyle(fontSize: 13.5, fontWeight: FontWeight.w700, color: color)),
    ]);
  }
}

class _TxnTile extends StatelessWidget {
  final AppState app;
  final Txn txn;
  final bool incomeLike;
  final bool neutral;
  final VoidCallback onTap;
  const _TxnTile({required this.app, required this.txn, required this.incomeLike, required this.neutral, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final catName = app.categoryName(txn.categoryId);
    final iconName = txn.kind == 'transfer' ? '转账' : (catName.isEmpty ? kindLabel(txn.kind) : catName);
    final title = txnTitle(app, txn);
    final subtitle = txnSubtitle(app, txn);
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final amountColor = neutral ? scheme.onSurface : (incomeLike ? incomeColor : scheme.onSurface);
    final prefix = neutral ? '' : (incomeLike ? '+' : '-');
    return InkWell(
      borderRadius: BorderRadius.circular(16),
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 10),
        child: Row(children: [
          txn.kind == 'transfer'
              ? Container(width: 42, height: 42, decoration: BoxDecoration(color: scheme.primary.withValues(alpha: 0.11), borderRadius: BorderRadius.circular(13)), child: Icon(Icons.swap_horiz_rounded, color: scheme.primary))
              : CategoryBadge(name: catName.isEmpty ? iconName : catName, kind: incomeLike && txn.kind == 'income' ? 'income' : 'expense'),
          const SizedBox(width: 12),
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(children: [
              Flexible(child: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w700))),
              if (txn.kind != 'expense' && txn.kind != 'income') ...[const SizedBox(width: 6), StatusPill(label: kindLabel(txn.kind), color: neutral ? scheme.onSurfaceVariant : (incomeLike ? incomeColor : accentColor))],
              if ((txn.source).startsWith('import')) ...[const SizedBox(width: 6), StatusPill(label: '导入', color: scheme.primary)],
            ]),
            if (subtitle.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 3), child: Text(subtitle, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant))),
          ])),
          const SizedBox(width: 8),
          Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Text('$prefix${formatMinor(txn.displayAmountMinor, currency: currency)}', style: TextStyle(fontSize: 15.5, fontWeight: FontWeight.w800, color: amountColor, fontFeatures: const [FontFeature.tabularFigures()])),
            if (txn.isVoided) const Padding(padding: EdgeInsets.only(top: 2), child: Text('已作废', style: TextStyle(fontSize: 11, color: Colors.grey))),
          ]),
        ]),
      ),
    );
  }
}
