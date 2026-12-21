import 'package:material_ui/material_ui.dart';

import '../models.dart';
import '../theme.dart';
import '../widgets.dart';

class ReportsPage extends StatelessWidget {
  const ReportsPage({super.key});

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final s = app.summary;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final expenseCats = (s?.byCategory ?? []).where((c) => c.kind == 'expense' && c.amountMinor > 0).toList()..sort((a, b) => b.amountMinor.compareTo(a.amountMinor));
    final incomeCats = (s?.byCategory ?? []).where((c) => c.kind == 'income' && c.amountMinor > 0).toList()..sort((a, b) => b.amountMinor.compareTo(a.amountMinor));
    final segments = expenseCats.take(6).map((c) => DonutSegment(c.name, c.amountMinor, categoryColor(c.name))).toList();
    final otherSum = expenseCats.skip(6).fold<int>(0, (a, c) => a + c.amountMinor);
    if (otherSum > 0) segments.add(DonutSegment('其他', otherSum, scheme.outlineVariant));
    return CustomScrollView(slivers: [
      SliverToBoxAdapter(child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 8, 20, 110),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            Expanded(child: Text('收支报表', style: TextStyle(fontSize: 24, fontWeight: FontWeight.w800, color: scheme.onSurface, letterSpacing: -0.3))),
            MonthSwitcher(month: app.month, onPrev: () => app.changeMonth(-1), onNext: () => app.changeMonth(1)),
          ]),
          const SizedBox(height: 14),
          if (s == null) const LinearProgressIndicator() else ...[
            Row(children: [
              Expanded(child: _ReportStat(label: '收入', amount: s.incomeMinor, currency: currency, color: incomeColor, icon: Icons.south_west_rounded)),
              const SizedBox(width: 10),
              Expanded(child: _ReportStat(label: '支出', amount: s.expenseMinor, currency: currency, color: expenseColor, icon: Icons.north_east_rounded)),
              const SizedBox(width: 10),
              Expanded(child: _ReportStat(label: '结余', amount: s.netMinor, currency: currency, color: s.netMinor >= 0 ? seedColor : expenseColor, icon: Icons.savings_outlined)),
            ]),
            const SizedBox(height: 16),
            AppCard(
              padding: const EdgeInsets.all(18),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  const Text('支出构成', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                  const Spacer(),
                  Text('共 ${expenseCats.length} 个分类', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
                ]),
                const SizedBox(height: 14),
                if (expenseCats.isEmpty)
                  Padding(padding: const EdgeInsets.symmetric(vertical: 18), child: Center(child: Column(children: [
                    Icon(Icons.donut_large_rounded, size: 40, color: scheme.onSurfaceVariant.withValues(alpha: 0.4)),
                    const SizedBox(height: 8),
                    Text('本月还没有支出记录', style: TextStyle(color: scheme.onSurfaceVariant, fontSize: 13)),
                  ])))
                else ...[
                  Row(children: [
                    DonutChart(segments: segments, size: 156, centerLabel: '总支出', centerValue: formatMinor(s.expenseMinor, currency: currency)),
                    const SizedBox(width: 18),
                    Expanded(child: Column(children: [
                      for (final c in expenseCats.take(5)) Padding(padding: const EdgeInsets.only(bottom: 8), child: Row(children: [
                        Container(width: 9, height: 9, decoration: BoxDecoration(color: categoryColor(c.name), shape: BoxShape.circle)),
                        const SizedBox(width: 7),
                        Expanded(child: Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600))),
                        Text('${s.expenseMinor <= 0 ? '0' : (c.amountMinor / s.expenseMinor * 100).toStringAsFixed(0)}%', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
                      ])),
                      if (expenseCats.length > 5) Text('还有 ${expenseCats.length - 5} 个分类', style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant)),
                    ])),
                  ]),
                  const SizedBox(height: 10),
                  Divider(color: scheme.outlineVariant.withValues(alpha: 0.4)),
                  const SizedBox(height: 8),
                  for (final c in expenseCats) Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Row(children: [
                    CategoryBadge(name: c.name, size: 34),
                    const SizedBox(width: 10),
                    Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Row(children: [
                        Expanded(child: Text(c.name, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5))),
                        Text(formatMinor(c.amountMinor, currency: currency), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5)),
                      ]),
                      const SizedBox(height: 5),
                      ClipRRect(borderRadius: BorderRadius.circular(99), child: LinearProgressIndicator(
                        value: s.expenseMinor <= 0 ? 0 : (c.amountMinor / s.expenseMinor).clamp(0.0, 1.0),
                        minHeight: 4, backgroundColor: scheme.outlineVariant.withValues(alpha: 0.3), color: categoryColor(c.name),
                      )),
                    ])),
                    const SizedBox(width: 10),
                    SizedBox(width: 38, child: Text('${s.expenseMinor <= 0 ? '0' : (c.amountMinor / s.expenseMinor * 100).toStringAsFixed(0)}%', textAlign: TextAlign.right, style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant))),
                  ])),
                ],
              ]),
            ),
            const SizedBox(height: 14),
            if (incomeCats.isNotEmpty) AppCard(
              padding: const EdgeInsets.all(18),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                const Text('收入构成', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                const SizedBox(height: 10),
                for (final c in incomeCats) Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Row(children: [
                  CategoryBadge(name: c.name, kind: 'income', size: 34),
                  const SizedBox(width: 10),
                  Expanded(child: Text(c.name, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5))),
                  Text(formatMinor(c.amountMinor, currency: currency), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5, color: incomeColor)),
                ])),
              ]),
            ),
            if (incomeCats.isNotEmpty) const SizedBox(height: 14),
            AppCard(
              padding: const EdgeInsets.all(18),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                const Text('资产负债', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                const SizedBox(height: 12),
                Row(children: [
                  Expanded(child: _BalanceStat(label: '总资产', value: formatMinor(s.netWorth.assetsMinor, currency: currency))),
                  Expanded(child: _BalanceStat(label: '总负债', value: formatMinor(s.netWorth.liabilitiesMinor, currency: currency), color: expenseColor)),
                  Expanded(child: _BalanceStat(label: '净资产', value: formatMinor(s.netWorth.netMinor, currency: currency), color: seedColor)),
                ]),
                const SizedBox(height: 12),
                Divider(color: scheme.outlineVariant.withValues(alpha: 0.4)),
                for (final b in s.balances.where((b) => !b.archived)) Padding(padding: const EdgeInsets.only(top: 10), child: Row(children: [
                  Icon(b.kind == 'liability' ? Icons.credit_card_rounded : Icons.account_balance_wallet_outlined, size: 17, color: scheme.onSurfaceVariant),
                  const SizedBox(width: 8),
                  Expanded(child: Text(b.isSystem ? '${b.name}（系统）' : b.name, style: TextStyle(fontSize: 13.5, color: b.isSystem ? scheme.onSurfaceVariant : scheme.onSurface, fontWeight: FontWeight.w600))),
                  Text(formatMinor(b.balanceMinor, currency: b.currency), style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5, color: b.balanceMinor < 0 ? expenseColor : scheme.onSurface)),
                ])),
              ]),
            ),
            const SizedBox(height: 12),
            Center(child: Text('报表口径：复式记账分录入账；退款与报销冲减支出，不计为收入。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
          ],
        ]),
      )),
    ]);
  }
}

class _ReportStat extends StatelessWidget {
  final String label;
  final int amount;
  final String currency;
  final Color color;
  final IconData icon;
  const _ReportStat({required this.label, required this.amount, required this.currency, required this.color, required this.icon});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return AppCard(padding: const EdgeInsets.all(13), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [Icon(icon, size: 15, color: color), const SizedBox(width: 4), Text(label, style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
      const SizedBox(height: 8),
      FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Text(formatMinor(amount, currency: currency), style: TextStyle(fontSize: 17, fontWeight: FontWeight.w800, color: amount < 0 ? expenseColor : scheme.onSurface, letterSpacing: -0.3))),
    ]));
  }
}

class _BalanceStat extends StatelessWidget {
  final String label, value;
  final Color? color;
  const _BalanceStat({required this.label, required this.value, this.color});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(label, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
      const SizedBox(height: 3),
      FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Text(value, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w800, color: color ?? scheme.onSurface))),
    ]);
  }
}
