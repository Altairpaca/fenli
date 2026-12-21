import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';

class BudgetsPage extends StatelessWidget {
  const BudgetsPage({super.key});

  Future<void> _editBudget(BuildContext context, AppState app, {BudgetItem? existing}) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final amountCtrl = TextEditingController(text: existing == null ? '' : formatMinor(existing.amountMinor, currency: currency, symbol: false).replaceAll(',', ''));
    String? categoryId = existing?.categoryId;
    String? error;
    var saving = false;
    final month = monthStr(app.month);
    final usedCats = app.budgets.where((b) => b.categoryId != null && b.categoryId != existing?.categoryId).map((b) => b.categoryId!).toSet();
    final availCats = app.expenseCategories.where((c) => !usedCats.contains(c.id)).toList();
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: Text(existing == null ? '设置预算' : '修改预算'),
        content: SizedBox(width: 360, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(monthTitle(app.month), style: TextStyle(fontSize: 12.5, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
          const SizedBox(height: 12),
          if (existing == null) ...[
            DropdownButtonFormField<String?>(
              initialValue: categoryId,
              isExpanded: true,
              decoration: const InputDecoration(labelText: '预算范围'),
              items: [
                const DropdownMenuItem<String?>(value: null, child: Text('月度总预算')),
                ...availCats.map((c) => DropdownMenuItem<String?>(value: c.id, child: Text('分类：${c.name}'))),
              ],
              onChanged: saving ? null : (v) => setState(() => categoryId = v),
            ),
            const SizedBox(height: 12),
          ] else Padding(padding: const EdgeInsets.only(bottom: 12), child: Text(existing.categoryId == null ? '月度总预算' : '分类预算：${existing.categoryName ?? ''}', style: const TextStyle(fontWeight: FontWeight.w700))),
          TextField(controller: amountCtrl, keyboardType: const TextInputType.numberWithOptions(decimal: true), autofocus: true, decoration: InputDecoration(labelText: '预算金额', prefixText: '¥ ', hintText: '例如 3000')),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ])),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            try {
              final minor = parseAmountToMinor(amountCtrl.text, currency: currency);
              if (minor < 0) throw const FormatException('预算金额不能为负数');
              setState(() { saving = true; error = null; });
              await app.saveBudget(month: month, categoryId: categoryId, amountMinor: minor);
              if (ctx.mounted) Navigator.pop(ctx);
              if (context.mounted) showToast(context, '预算已保存');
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
    amountCtrl.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final total = app.budgets.where((b) => b.categoryId == null && b.amountMinor > 0).firstOrNull;
    final cats = app.budgets.where((b) => b.categoryId != null && b.amountMinor > 0).toList();
    return Scaffold(
      appBar: PreferredSize(preferredSize: const Size.fromHeight(68), child: PageHeader(title: '预算', subtitle: monthTitle(app.month), actions: [
        IconButton(onPressed: app.canEdit ? () => _editBudget(context, app) : null, tooltip: '添加预算', icon: const Icon(Icons.add_rounded), style: IconButton.styleFrom(backgroundColor: scheme.primary, foregroundColor: Colors.white)),
      ])),
      body: RefreshIndicator(
        onRefresh: () => app.reload(),
        child: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
          Row(mainAxisAlignment: MainAxisAlignment.center, children: [MonthSwitcher(month: app.month, onPrev: () => app.changeMonth(-1), onNext: () => app.changeMonth(1))]),
          const SizedBox(height: 12),
          if (total == null && cats.isEmpty)
            EmptyState(icon: Icons.track_changes_rounded, title: '还没有预算', subtitle: '为每个月设置总预算或分类预算，控制支出节奏', actionLabel: app.canEdit ? '设置总预算' : null, onAction: app.canEdit ? () => _editBudget(context, app) : null)
          else ...[
            if (total != null) _BudgetCard(item: total, currency: currency, isTotal: true, canEdit: app.canEdit, onEdit: () => _editBudget(context, app, existing: total)),
            if (total != null) const SizedBox(height: 16),
            if (cats.isNotEmpty) ...[
              Row(children: [
                const Text('分类预算', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                const Spacer(),
                if (app.canEdit) TextButton.icon(onPressed: () => _editBudget(context, app), icon: const Icon(Icons.add_rounded, size: 17), label: const Text('添加分类预算')),
              ]),
              const SizedBox(height: 6),
              for (final b in cats) Padding(padding: const EdgeInsets.only(bottom: 10), child: _BudgetCard(item: b, currency: currency, isTotal: false, canEdit: app.canEdit, onEdit: () => _editBudget(context, app, existing: b))),
            ],
            const SizedBox(height: 10),
            Center(child: Text('预算仅统计当月非作废交易；报销/退款会冲减对应分类支出。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
          ],
        ]),
      ),
    );
  }
}

class _BudgetCard extends StatelessWidget {
  final BudgetItem item;
  final String currency;
  final bool isTotal;
  final bool canEdit;
  final VoidCallback onEdit;
  const _BudgetCard({required this.item, required this.currency, required this.isTotal, required this.canEdit, required this.onEdit});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ratio = item.amountMinor <= 0 ? 0.0 : item.spentMinor / item.amountMinor;
    final over = item.spentMinor > item.amountMinor;
    final warn = !over && ratio >= 0.8;
    final color = over ? expenseColor : (warn ? accentColor : seedColor);
    final remaining = item.amountMinor - item.spentMinor;
    return AppCard(
      onTap: canEdit ? onEdit : null,
      padding: const EdgeInsets.all(18),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          if (isTotal) Container(width: 38, height: 38, decoration: BoxDecoration(color: color.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(12)), child: Icon(Icons.track_changes_rounded, color: color, size: 20))
          else CategoryBadge(name: item.categoryName ?? '分类', size: 38),
          const SizedBox(width: 10),
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(isTotal ? '月度总预算' : (item.categoryName ?? '分类预算'), style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w800)),
            const SizedBox(height: 2),
            Text(over ? '已超支 ${formatMinor(-remaining, currency: currency)}' : '剩余 ${formatMinor(remaining, currency: currency)}', style: TextStyle(fontSize: 12, color: over ? expenseColor : scheme.onSurfaceVariant, fontWeight: FontWeight.w600)),
          ])),
          Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Text(formatMinor(item.spentMinor, currency: currency), style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800, color: over ? expenseColor : scheme.onSurface)),
            Text('预算 ${formatMinor(item.amountMinor, currency: currency)}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
          ]),
        ]),
        const SizedBox(height: 14),
        ClipRRect(borderRadius: BorderRadius.circular(99), child: LinearProgressIndicator(value: ratio.clamp(0.0, 1.0), minHeight: 8, backgroundColor: scheme.outlineVariant.withValues(alpha: 0.3), color: color)),
        const SizedBox(height: 6),
        Row(children: [
          Text(over ? '超出 ${(ratio * 100).toStringAsFixed(0)}%' : '已用 ${(ratio * 100).clamp(0, 100).toStringAsFixed(0)}%', style: TextStyle(fontSize: 11.5, color: color, fontWeight: FontWeight.w600)),
          const Spacer(),
          if (canEdit) Icon(Icons.edit_outlined, size: 15, color: scheme.onSurfaceVariant),
        ]),
      ]),
    );
  }
}
