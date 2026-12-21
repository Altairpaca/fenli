import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'models.dart';
import 'state.dart';
import 'theme.dart';

class AppScope extends InheritedNotifier<AppState> {
  const AppScope({super.key, required AppState state, required super.child}) : super(notifier: state);
  static AppState of(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<AppScope>();
    assert(scope != null, 'AppScope not found in widget tree');
    return scope!.notifier!;
  }
  static AppState read(BuildContext context) {
    final el = context.getElementForInheritedWidgetOfExactType<AppScope>();
    final scope = el?.widget as AppScope?;
    return scope!.notifier!;
  }
}

void showToast(BuildContext context, String message, {bool error = false}) {
  final messenger = ScaffoldMessenger.maybeOf(context);
  if (messenger == null) return;
  messenger.hideCurrentSnackBar();
  messenger.showSnackBar(SnackBar(
    backgroundColor: error ? const Color(0xFFB91C1C) : null,
    content: Row(mainAxisSize: MainAxisSize.min, children: [
      Icon(error ? Icons.error_outline : Icons.check_circle_outline, size: 18, color: error ? Colors.white : null),
      const SizedBox(width: 8),
      Flexible(child: Text(message, style: TextStyle(color: error ? Colors.white : null))),
    ]),
  ));
}

Future<bool> confirmDialog(BuildContext context, {required String title, required String message, String confirmLabel = '确定', bool destructive = false}) async {
  final result = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(title, style: const TextStyle(fontWeight: FontWeight.w700)),
      content: Text(message),
      actions: [
        TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('取消')),
        FilledButton(
          style: destructive ? FilledButton.styleFrom(backgroundColor: expenseColor) : null,
          onPressed: () => Navigator.pop(ctx, true),
          child: Text(confirmLabel),
        ),
      ],
    ),
  );
  return result ?? false;
}

class AppCard extends StatelessWidget {
  final Widget child;
  final EdgeInsetsGeometry padding;
  final VoidCallback? onTap;
  final Color? color;
  final Gradient? gradient;
  final BoxBorder? border;
  const AppCard({super.key, required this.child, this.padding = const EdgeInsets.all(18), this.onTap, this.color, this.gradient, this.border});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final card = Container(
      decoration: BoxDecoration(
        color: color ?? (gradient == null ? scheme.surface : null),
        gradient: gradient,
        borderRadius: BorderRadius.circular(22),
        border: border ?? (gradient == null ? Border.all(color: scheme.outlineVariant.withValues(alpha: 0.35)) : null),
        boxShadow: [
          if (gradient == null) BoxShadow(color: Colors.black.withValues(alpha: Theme.of(context).brightness == Brightness.dark ? 0.12 : 0.03), blurRadius: 18, offset: const Offset(0, 6)),
        ],
      ),
      padding: padding,
      child: child,
    );
    if (onTap == null) return card;
    return Material(color: Colors.transparent, child: InkWell(borderRadius: BorderRadius.circular(22), onTap: onTap, child: card));
  }
}

class AppLogo extends StatelessWidget {
  final double size;
  const AppLogo({super.key, this.size = 44});
  @override
  Widget build(BuildContext context) {
    return Container(
      width: size, height: size,
      decoration: BoxDecoration(
        gradient: const LinearGradient(colors: [Color(0xFF0F766E), Color(0xFF14B8A6)], begin: Alignment.topLeft, end: Alignment.bottomRight),
        borderRadius: BorderRadius.circular(size * 0.3),
        boxShadow: [BoxShadow(color: const Color(0xFF0F766E).withValues(alpha: 0.28), blurRadius: 12, offset: const Offset(0, 4))],
      ),
      alignment: Alignment.center,
      child: Text('合', style: TextStyle(color: Colors.white, fontSize: size * 0.5, fontWeight: FontWeight.w900, height: 1)),
    );
  }
}

class PageHeader extends StatelessWidget {
  final String title;
  final String? subtitle;
  final List<Widget> actions;
  final bool showBack;
  const PageHeader({super.key, required this.title, this.subtitle, this.actions = const [], this.showBack = true});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 14, 20, 10),
      child: Row(children: [
        if (showBack) ...[
          IconButton(onPressed: () => Navigator.of(context).maybePop(), icon: const Icon(Icons.arrow_back_rounded), style: IconButton.styleFrom(backgroundColor: scheme.surface, side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.5)))),
          const SizedBox(width: 12),
        ],
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(title, style: const TextStyle(fontSize: 24, fontWeight: FontWeight.w800, letterSpacing: -0.3)),
          if (subtitle != null) Padding(padding: const EdgeInsets.only(top: 2), child: Text(subtitle!, style: TextStyle(fontSize: 13, color: scheme.onSurfaceVariant))),
        ])),
        ...actions,
      ]),
    );
  }
}

class SectionTitle extends StatelessWidget {
  final String title;
  final String? actionLabel;
  final VoidCallback? onAction;
  const SectionTitle({super.key, required this.title, this.actionLabel, this.onAction});
  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(4, 8, 4, 10),
      child: Row(children: [
        Expanded(child: Text(title, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800))),
        if (actionLabel != null) TextButton(onPressed: onAction, child: Text(actionLabel!, style: const TextStyle(fontWeight: FontWeight.w600))),
      ]),
    );
  }
}

class StatusPill extends StatelessWidget {
  final String label;
  final Color color;
  final IconData? icon;
  const StatusPill({super.key, required this.label, required this.color, this.icon});
  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
      decoration: BoxDecoration(color: color.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(999)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        if (icon != null) Icon(icon, size: 12, color: color),
        if (icon != null) const SizedBox(width: 3),
        Text(label, style: TextStyle(color: color, fontSize: 11.5, fontWeight: FontWeight.w700)),
      ]),
    );
  }
}

IconData categoryIcon(String name) {
  if (name.contains('餐') || name.contains('食')) return Icons.restaurant_rounded;
  if (name.contains('交通') || name.contains('出行')) return Icons.directions_bus_rounded;
  if (name.contains('购物')) return Icons.shopping_bag_rounded;
  if (name.contains('住') || name.contains('房')) return Icons.home_rounded;
  if (name.contains('娱乐')) return Icons.sports_esports_rounded;
  if (name.contains('医疗')) return Icons.local_hospital_rounded;
  if (name.contains('学习') || name.contains('教育')) return Icons.school_rounded;
  if (name.contains('人情')) return Icons.favorite_rounded;
  if (name.contains('工资')) return Icons.payments_rounded;
  if (name.contains('奖金')) return Icons.emoji_events_rounded;
  if (name.contains('兼职')) return Icons.work_rounded;
  if (name.contains('投资') || name.contains('收益')) return Icons.trending_up_rounded;
  if (name.contains('红包')) return Icons.redeem_rounded;
  if (name.contains('利息')) return Icons.percent_rounded;
  if (name.contains('其他')) return Icons.more_horiz_rounded;
  return Icons.sell_rounded;
}

const categoryPalette = <Color>[
  Color(0xFF0F766E), Color(0xFFD97706), Color(0xFF2563EB), Color(0xFFDB2777), Color(0xFF7C3AED),
  Color(0xFF059669), Color(0xFFDC2626), Color(0xFF0891B2), Color(0xFF65A30D), Color(0xFFEA580C),
  Color(0xFF4F46E5), Color(0xFF9333EA),
];

Color categoryColor(String name) {
  var hash = 0;
  for (final c in name.runes) { hash = (hash * 31 + c) & 0x7fffffff; }
  return categoryPalette[hash % categoryPalette.length];
}

class CategoryBadge extends StatelessWidget {
  final String name;
  final String kind;
  final double size;
  const CategoryBadge({super.key, required this.name, this.kind = 'expense', this.size = 42});
  @override
  Widget build(BuildContext context) {
    final color = kind == 'income' ? incomeColor : categoryColor(name);
    return Container(
      width: size, height: size,
      decoration: BoxDecoration(color: color.withValues(alpha: 0.13), borderRadius: BorderRadius.circular(size * 0.32)),
      child: Icon(categoryIcon(name), color: color, size: size * 0.52),
    );
  }
}

class AmountText extends StatelessWidget {
  final int amountMinor;
  final String currency;
  final bool expense;
  final bool sign;
  final double size;
  final Color? color;
  const AmountText({super.key, required this.amountMinor, this.currency = 'CNY', this.expense = true, this.sign = true, this.size = 16, this.color});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final c = color ?? (expense ? scheme.onSurface : incomeColor);
    final text = '${sign ? (expense ? '-' : '+') : ''}${formatMinor(amountMinor.abs(), currency: currency)}';
    return Text(text, style: TextStyle(fontSize: size, fontWeight: FontWeight.w700, color: c, fontFeatures: const [FontFeature.tabularFigures()]));
  }
}

class EmptyState extends StatelessWidget {
  final IconData icon;
  final String title;
  final String? subtitle;
  final String? actionLabel;
  final VoidCallback? onAction;
  const EmptyState({super.key, required this.icon, required this.title, this.subtitle, this.actionLabel, this.onAction});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Center(child: Padding(padding: const EdgeInsets.all(32), child: Column(mainAxisSize: MainAxisSize.min, children: [
      Container(padding: const EdgeInsets.all(18), decoration: BoxDecoration(color: scheme.primary.withValues(alpha: 0.08), shape: BoxShape.circle), child: Icon(icon, size: 36, color: scheme.primary)),
      const SizedBox(height: 16),
      Text(title, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700), textAlign: TextAlign.center),
      if (subtitle != null) Padding(padding: const EdgeInsets.only(top: 6), child: Text(subtitle!, style: TextStyle(color: scheme.onSurfaceVariant, fontSize: 13.5), textAlign: TextAlign.center)),
      if (actionLabel != null) Padding(padding: const EdgeInsets.only(top: 18), child: FilledButton(onPressed: onAction, child: Text(actionLabel!))),
    ])));
  }
}

class DonutSegment {
  final String label;
  final int value;
  final Color color;
  const DonutSegment(this.label, this.value, this.color);
}

class DonutChart extends StatelessWidget {
  final List<DonutSegment> segments;
  final double size;
  final String centerLabel;
  final String centerValue;
  const DonutChart({super.key, required this.segments, this.size = 170, required this.centerLabel, required this.centerValue});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return SizedBox(
      width: size, height: size,
      child: CustomPaint(
        painter: _DonutPainter(segments: segments, trackColor: scheme.outlineVariant.withValues(alpha: 0.3)),
        child: Center(child: Column(mainAxisSize: MainAxisSize.min, children: [
          Text(centerLabel, style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w500)),
          const SizedBox(height: 2),
          Text(centerValue, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800), textAlign: TextAlign.center),
        ])),
      ),
    );
  }
}

class _DonutPainter extends CustomPainter {
  final List<DonutSegment> segments;
  final Color trackColor;
  _DonutPainter({required this.segments, required this.trackColor});
  @override
  void paint(Canvas canvas, Size size) {
    final stroke = size.width * 0.145;
    final rect = Offset.zero & size;
    final center = rect.center;
    final radius = (size.width - stroke) / 2;
    final paintTrack = Paint()..style = PaintingStyle.stroke..strokeWidth = stroke..color = trackColor;
    canvas.drawCircle(center, radius, paintTrack);
    final total = segments.fold<int>(0, (a, s) => a + s.value);
    if (total <= 0) return;
    var start = -math.pi / 2;
    const gap = 0.035;
    for (final seg in segments) {
      final sweep = (seg.value / total) * math.pi * 2;
      if (sweep <= 0) continue;
      final drawSweep = math.max(sweep - gap, 0.01);
      final paint = Paint()..style = PaintingStyle.stroke..strokeWidth = stroke..strokeCap = StrokeCap.butt..color = seg.color;
      canvas.drawArc(Rect.fromCircle(center: center, radius: radius), start, drawSweep, false, paint);
      start += sweep;
    }
  }
  @override
  bool shouldRepaint(covariant _DonutPainter old) => old.segments != segments || old.trackColor != trackColor;
}

class QuickAction extends StatelessWidget {
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final Color? color;
  const QuickAction({super.key, required this.icon, required this.label, required this.onTap, this.color});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final c = color ?? scheme.primary;
    return InkWell(borderRadius: BorderRadius.circular(18), onTap: onTap, child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Container(width: 48, height: 48, decoration: BoxDecoration(color: c.withValues(alpha: 0.11), borderRadius: BorderRadius.circular(16)), child: Icon(icon, color: c, size: 24)),
        const SizedBox(height: 7),
        Text(label, style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600), textAlign: TextAlign.center),
      ]),
    ));
  }
}

class MonthSwitcher extends StatelessWidget {
  final DateTime month;
  final VoidCallback onPrev;
  final VoidCallback onNext;
  const MonthSwitcher({super.key, required this.month, required this.onPrev, required this.onNext});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Row(mainAxisSize: MainAxisSize.min, children: [
      IconButton(onPressed: onPrev, icon: const Icon(Icons.chevron_left_rounded), visualDensity: VisualDensity.compact, style: IconButton.styleFrom(backgroundColor: scheme.surface)),
      Padding(padding: const EdgeInsets.symmetric(horizontal: 8), child: Text(monthTitle(month), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 14))),
      IconButton(onPressed: onNext, icon: const Icon(Icons.chevron_right_rounded), visualDensity: VisualDensity.compact, style: IconButton.styleFrom(backgroundColor: scheme.surface)),
    ]);
  }
}

/// Simple input helper for amount with prefix and decimal validation.
class AmountInput extends StatelessWidget {
  final TextEditingController controller;
  final String currency;
  final String label;
  final bool autofocus;
  const AmountInput({super.key, required this.controller, this.currency = 'CNY', this.label = '金额', this.autofocus = false});
  @override
  Widget build(BuildContext context) {
    return TextField(
      controller: controller,
      autofocus: autofocus,
      keyboardType: const TextInputType.numberWithOptions(decimal: true, signed: true),
      style: const TextStyle(fontSize: 28, fontWeight: FontWeight.w800, letterSpacing: -0.5),
      decoration: InputDecoration(
        labelText: label,
        prefixText: '¥ ',
        prefixStyle: const TextStyle(fontSize: 24, fontWeight: FontWeight.w700),
        hintText: '0.00',
        helperText: '支持小数；退款/报销会自动冲减对应支出',
      ),
    );
  }
}

String txnTitle(AppState app, Txn t) {
  if ((t.payee ?? '').isNotEmpty) return t.payee!;
  if (t.kind == 'transfer') {
    final ids = t.accountIds;
    if (ids.length >= 2) return '${app.accountName(ids.first)} → ${app.accountName(ids[1])}';
    return '转账';
  }
  final cat = app.categoryName(t.categoryId);
  if (cat.isNotEmpty) return cat;
  return kindLabel(t.kind);
}

String txnSubtitle(AppState app, Txn t) {
  final parts = <String>[];
  final catId = t.categoryId;
  if (catId != null && t.kind != 'transfer') parts.add(app.categoryName(catId));
  if (t.kind == 'transfer') {
    parts.add('转账');
  } else {
    final aid = t.accountIds.where((id) => app.accountById(id) != null).firstOrNull;
    if (aid != null) parts.add(app.accountName(aid));
  }
  if ((t.note ?? '').isNotEmpty) parts.add(t.note!);
  return parts.where((s) => s.isNotEmpty).join(' · ');
}

bool isExpenseLike(Txn t) => const ['expense', 'refund', 'loan_lend', 'loan_repayment', 'reimbursement_claim'].contains(t.kind);
