import 'package:material_ui/material_ui.dart';

import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';
import 'budgets_page.dart';
import 'loans_page.dart';
import 'manage_pages.dart';
import 'reimbursements_page.dart';
import 'transaction_sheet.dart';

class OverviewPage extends StatelessWidget {
  const OverviewPage({super.key});

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final s = app.summary;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final nw = s?.netWorth;
    final totalBudget = app.budgets.where((b) => b.categoryId == null).firstOrNull;
    final recent = app.txns.take(6).toList();
    return RefreshIndicator(
      onRefresh: () => app.reload(),
      child: CustomScrollView(physics: const AlwaysScrollableScrollPhysics(), slivers: [
        SliverToBoxAdapter(child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 8, 20, 110),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [
              Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text('你好，${app.user?.displayName ?? ''}', style: TextStyle(fontSize: 13, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w500)),
                const SizedBox(height: 2),
                Text('今天也把每一分记清楚', style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800, letterSpacing: -0.3)),
              ])),
              MonthSwitcher(month: app.month, onPrev: () => app.changeMonth(-1), onNext: () => app.changeMonth(1)),
            ]),
            const SizedBox(height: 14),
            // Net worth hero
            Container(
              padding: const EdgeInsets.all(22),
              decoration: BoxDecoration(
                gradient: const LinearGradient(colors: [Color(0xFF0B5F59), Color(0xFF0F766E), Color(0xFF14917F)], begin: Alignment.topLeft, end: Alignment.bottomRight),
                borderRadius: BorderRadius.circular(26),
                boxShadow: [BoxShadow(color: const Color(0xFF0F766E).withValues(alpha: 0.25), blurRadius: 24, offset: const Offset(0, 10))],
              ),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  const Icon(Icons.account_balance_wallet_rounded, color: Colors.white70, size: 18),
                  const SizedBox(width: 7),
                  Text('净资产 · ${monthTitle(app.month)}', style: const TextStyle(color: Colors.white70, fontSize: 13, fontWeight: FontWeight.w600)),
                  const Spacer(),
                  Container(padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4), decoration: BoxDecoration(color: Colors.white.withValues(alpha: 0.14), borderRadius: BorderRadius.circular(999)), child: Text('自托管', style: TextStyle(color: Colors.white.withValues(alpha: 0.9), fontSize: 11, fontWeight: FontWeight.w700))),
                ]),
                const SizedBox(height: 12),
                Text(nw == null ? '—' : formatMinor(nw.netMinor, currency: currency), style: const TextStyle(color: Colors.white, fontSize: 36, fontWeight: FontWeight.w900, letterSpacing: -1.2, fontFeatures: [FontFeature.tabularFigures()])),
                const SizedBox(height: 18),
                Row(children: [
                  Expanded(child: _HeroStat(label: '总资产', value: nw == null ? '—' : formatMinor(nw.assetsMinor, currency: currency))),
                  Container(width: 1, height: 32, color: Colors.white.withValues(alpha: 0.22)),
                  const SizedBox(width: 16),
                  Expanded(child: _HeroStat(label: '总负债', value: nw == null ? '—' : formatMinor(nw.liabilitiesMinor, currency: currency))),
                ]),
              ]),
            ),
            const SizedBox(height: 16),
            // Month income/expense
            Row(children: [
              Expanded(child: AppCard(
                padding: const EdgeInsets.all(16),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Row(children: [Container(width: 30, height: 30, decoration: BoxDecoration(color: expenseColor.withValues(alpha: 0.1), borderRadius: BorderRadius.circular(10)), child: const Icon(Icons.north_east_rounded, size: 17, color: expenseColor)), const SizedBox(width: 8), Text('本月支出', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
                  const SizedBox(height: 10),
                  Text(s == null ? '—' : formatMinor(s.expenseMinor, currency: currency), style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w800, letterSpacing: -0.4)),
                  const SizedBox(height: 2),
                  Text('收入 ${s == null ? '—' : formatMinor(s.incomeMinor, currency: currency)}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
                ]),
              )),
              const SizedBox(width: 12),
              Expanded(child: AppCard(
                padding: const EdgeInsets.all(16),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Row(children: [Container(width: 30, height: 30, decoration: BoxDecoration(color: incomeColor.withValues(alpha: 0.1), borderRadius: BorderRadius.circular(10)), child: const Icon(Icons.savings_outlined, size: 17, color: incomeColor)), const SizedBox(width: 8), Text('本月结余', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600))]),
                  const SizedBox(height: 10),
                  Text(s == null ? '—' : formatMinor(s.netMinor, currency: currency), style: TextStyle(fontSize: 20, fontWeight: FontWeight.w800, letterSpacing: -0.4, color: (s?.netMinor ?? 0) >= 0 ? scheme.onSurface : expenseColor)),
                  const SizedBox(height: 2),
                  Text('预算执行 ${totalBudget == null ? '未设置' : '${(totalBudget.spentMinor / (totalBudget.amountMinor == 0 ? 1 : totalBudget.amountMinor) * 100).clamp(0, 999).toStringAsFixed(0)}%'}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
                ]),
              )),
            ]),
            if (totalBudget != null) ...[
              const SizedBox(height: 12),
              InkWell(
                borderRadius: BorderRadius.circular(22),
                onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const BudgetsPage())),
                child: AppCard(
                  padding: const EdgeInsets.all(16),
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Row(children: [
                      const Icon(Icons.track_changes_rounded, size: 18, color: seedColor),
                      const SizedBox(width: 8),
                      const Text('本月总预算', style: TextStyle(fontSize: 13.5, fontWeight: FontWeight.w700)),
                      const Spacer(),
                      Text('${formatMinor(totalBudget.spentMinor, currency: currency)} / ${formatMinor(totalBudget.amountMinor, currency: currency)}', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w600)),
                    ]),
                    const SizedBox(height: 10),
                    ClipRRect(borderRadius: BorderRadius.circular(99), child: LinearProgressIndicator(
                      value: totalBudget.amountMinor <= 0 ? 0 : (totalBudget.spentMinor / totalBudget.amountMinor).clamp(0.0, 1.0),
                      minHeight: 8,
                      backgroundColor: scheme.outlineVariant.withValues(alpha: 0.35),
                      color: totalBudget.spentMinor > totalBudget.amountMinor ? expenseColor : (totalBudget.spentMinor > totalBudget.amountMinor * 0.8 ? accentColor : seedColor),
                    )),
                  ]),
                ),
              ),
            ],
            const SizedBox(height: 20),
            // Quick actions
            AppCard(
              padding: const EdgeInsets.fromLTRB(10, 14, 10, 8),
              child: LayoutBuilder(builder: (context, constraints) {
                final itemWidth = (constraints.maxWidth - 8) / 4;
                final actions = [
                  QuickAction(icon: Icons.edit_note_rounded, label: '记一笔', onTap: () => showTransactionSheet(context)),
                  QuickAction(icon: Icons.handshake_outlined, label: '借贷', color: accentColor, onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const LoansPage()))),
                  QuickAction(icon: Icons.receipt_long_outlined, label: '报销', color: const Color(0xFF2563EB), onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const ReimbursementsPage()))),
                  QuickAction(icon: Icons.track_changes_rounded, label: '预算', color: const Color(0xFF7C3AED), onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const BudgetsPage()))),
                  QuickAction(icon: Icons.upload_file_rounded, label: '导入账单', color: const Color(0xFF0891B2), onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const ImportExportPage()))),
                  QuickAction(icon: Icons.account_balance_outlined, label: '账户分类', color: const Color(0xFFDB2777), onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const AccountsCategoriesPage()))),
                  QuickAction(icon: Icons.group_outlined, label: '成员', color: const Color(0xFF059669), onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const MembersPage()))),
                  QuickAction(icon: Icons.settings_outlined, label: '设置', color: scheme.onSurfaceVariant, onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const SettingsPage()))),
                ];
                return Wrap(spacing: 0, runSpacing: 4, children: [for (final a in actions) SizedBox(width: itemWidth, child: a)]);
              }),
            ),
            const SizedBox(height: 20),
            SectionTitle(title: '账户', actionLabel: '管理', onAction: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const AccountsCategoriesPage()))),
            if (s == null || s.balances.where((b) => !b.isSystem && !b.archived).isEmpty)
              AppCard(child: Padding(padding: const EdgeInsets.symmetric(vertical: 18), child: Center(child: Text('还没有账户，点击“管理”添加现金、银行卡或电子钱包', style: TextStyle(color: scheme.onSurfaceVariant, fontSize: 13)))))
            else
              SizedBox(height: 108, child: ListView.separated(
                scrollDirection: Axis.horizontal, itemCount: s.balances.where((b) => !b.isSystem && !b.archived).length,
                separatorBuilder: (_, _) => const SizedBox(width: 10),
                itemBuilder: (context, i) {
                  final b = s.balances.where((b) => !b.isSystem && !b.archived).toList()[i];
                  final isLiability = b.kind == 'liability';
                  final color = categoryPalette[i % categoryPalette.length];
                  return SizedBox(width: 164, child: AppCard(
                    padding: const EdgeInsets.all(14),
                    onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const AccountsCategoriesPage())),
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Row(children: [
                        Container(width: 32, height: 32, decoration: BoxDecoration(color: color.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(10)), child: Icon(isLiability ? Icons.credit_card_rounded : Icons.account_balance_wallet_outlined, size: 17, color: color)),
                        const SizedBox(width: 8),
                        Expanded(child: Text(b.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5))),
                      ]),
                      const Spacer(),
                      Text(subtypeLabel(b.subtype), style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant)),
                      const SizedBox(height: 2),
                      Text(formatMinor(b.balanceMinor, currency: b.currency), style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800, color: b.balanceMinor < 0 ? expenseColor : scheme.onSurface)),
                    ]),
                  ));
                },
              )),
            const SizedBox(height: 20),
            SectionTitle(title: '最近交易', actionLabel: '全部账单', onAction: () => AppScope.read(context).goTab(1)),
            if (recent.isEmpty)
              AppCard(child: Padding(padding: const EdgeInsets.symmetric(vertical: 22), child: Center(child: Column(children: [
                Icon(Icons.receipt_long_outlined, size: 32, color: scheme.onSurfaceVariant.withValues(alpha: 0.6)),
                const SizedBox(height: 8),
                Text('本月还没有交易', style: TextStyle(color: scheme.onSurfaceVariant, fontSize: 13)),
                const SizedBox(height: 10),
                OutlinedButton.icon(onPressed: () => showTransactionSheet(context), icon: const Icon(Icons.add_rounded, size: 18), label: const Text('记第一笔')),
              ]))))
            else
              AppCard(padding: const EdgeInsets.symmetric(vertical: 4, horizontal: 4), child: Column(children: [
                for (var i = 0; i < recent.length; i++) ...[
                  if (i > 0) Divider(indent: 60, endIndent: 12, color: scheme.outlineVariant.withValues(alpha: 0.35)),
                  _RecentTile(app: app, txn: recent[i]),
                ],
              ])),
          ]),
        )),
      ]),
    );
  }
}

class _HeroStat extends StatelessWidget {
  final String label, value;
  const _HeroStat({required this.label, required this.value});
  @override
  Widget build(BuildContext context) {
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(label, style: const TextStyle(color: Colors.white60, fontSize: 11.5, fontWeight: FontWeight.w600)),
      const SizedBox(height: 3),
      Text(value, style: const TextStyle(color: Colors.white, fontSize: 15.5, fontWeight: FontWeight.w700, fontFeatures: [FontFeature.tabularFigures()])),
    ]);
  }
}

class _RecentTile extends StatelessWidget {
  final AppState app;
  final Txn txn;
  const _RecentTile({required this.app, required this.txn});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final incomeLike = const ['income', 'refund', 'loan_borrow', 'reimbursement_payout'].contains(txn.kind);
    final neutral = const ['transfer', 'loan_repayment', 'reimbursement_claim', 'reimbursement_reversal'].contains(txn.kind);
    final catName = app.categoryName(txn.categoryId);
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    return InkWell(
      borderRadius: BorderRadius.circular(16),
      onTap: () { if (txn.isSimple && app.canEdit) { showTransactionSheet(context, txn: txn); } },
      child: Padding(padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 9), child: Row(children: [
        txn.kind == 'transfer' ? Container(width: 42, height: 42, decoration: BoxDecoration(color: scheme.primary.withValues(alpha: 0.11), borderRadius: BorderRadius.circular(13)), child: Icon(Icons.swap_horiz_rounded, color: scheme.primary)) : CategoryBadge(name: catName.isEmpty ? kindLabel(txn.kind) : catName, kind: txn.kind == 'income' ? 'income' : 'expense'),
        const SizedBox(width: 12),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(txnTitle(app, txn), maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 14.5, fontWeight: FontWeight.w700)),
          const SizedBox(height: 2),
          Text('${compactDateLabel(txn.occurredOn)}${txnSubtitle(app, txn).isEmpty ? '' : ' · ${txnSubtitle(app, txn)}'}', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
        ])),
        const SizedBox(width: 8),
        Text('${neutral ? '' : (incomeLike ? '+' : '-')}${formatMinor(txn.displayAmountMinor, currency: currency)}', style: TextStyle(fontSize: 14.5, fontWeight: FontWeight.w800, color: neutral ? scheme.onSurface : (incomeLike ? incomeColor : scheme.onSurface), fontFeatures: const [FontFeature.tabularFigures()])),
      ])),
    );
  }
}
