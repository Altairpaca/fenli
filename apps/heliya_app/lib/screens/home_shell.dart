import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../widgets.dart';
import 'auth_screen.dart';
import 'manage_pages.dart';
import 'overview_page.dart';
import 'reports_page.dart';
import 'transaction_sheet.dart';
import 'transactions_page.dart';

class HomeShell extends StatelessWidget {
  const HomeShell({super.key});

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    if (!app.initialized) {
      return Scaffold(body: Center(child: Column(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 64), const SizedBox(height: 18), Text('合厘 Heliya', style: TextStyle(fontSize: 22, fontWeight: FontWeight.w800)), const SizedBox(height: 14), const SizedBox(width: 22, height: 22, child: CircularProgressIndicator(strokeWidth: 2.4))])));
    }
    if (app.user == null) return const AuthScreen();
    if (app.ledger == null) return const NoLedgerPage();
    return const _Home();
  }
}

class _Home extends StatelessWidget {
  const _Home();

  Future<void> _createLedger(BuildContext context, AppState app) async {
    final ctrl = TextEditingController();
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: const Text('新建账本'),
        content: SizedBox(width: 340, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          TextField(controller: ctrl, autofocus: true, decoration: const InputDecoration(labelText: '账本名称', hintText: '例如：家庭账本 / 旅行 / 副业')),
          const SizedBox(height: 8),
          Text('本位币默认人民币（CNY）；每个账本拥有独立的账户、分类、成员与统计。', style: TextStyle(fontSize: 12, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Color(0xFFDC2626), fontSize: 12.5))),
        ])),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (ctrl.text.trim().isEmpty) throw const FormatException('请输入账本名称');
              await app.createLedger(ctrl.text.trim());
              if (ctx.mounted) Navigator.pop(ctx);
            } on FormatException catch (e) {
              setState(() { saving = false; error = e.message; });
            } on ApiException catch (e) {
              setState(() { saving = false; error = e.message; });
            } catch (e) {
              setState(() { saving = false; error = e.toString(); });
            }
          }, child: const Text('创建')),
        ],
      )),
    );
    ctrl.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final pages = const [OverviewPage(), TransactionsPage(), ReportsPage(), SettingsPage()];
    final width = MediaQuery.of(context).size.width;
    final wide = width >= 1000;

    void onSelectTab(int i) => app.goTab(i);

    final ledgerSelector = _LedgerSelector(app: app, onCreate: () => _createLedger(context, app));

    if (wide) {
      return Scaffold(
        body: Row(children: [
          NavigationRail(
            selectedIndex: app.tabIndex,
            onDestinationSelected: onSelectTab,
            extended: width >= 1250,
            minExtendedWidth: 196,
            backgroundColor: scheme.surface,
            indicatorColor: scheme.primary.withValues(alpha: 0.12),
            leading: Padding(padding: const EdgeInsets.fromLTRB(12, 16, 12, 12), child: Row(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 38), if (width >= 1250) const Padding(padding: EdgeInsets.only(left: 10), child: Text('合厘 Heliya', style: TextStyle(fontSize: 19, fontWeight: FontWeight.w900, letterSpacing: -0.4)))]))
            ,
            destinations: const [
              NavigationRailDestination(icon: Icon(Icons.home_rounded), selectedIcon: Icon(Icons.home_rounded), label: Text('概览')),
              NavigationRailDestination(icon: Icon(Icons.receipt_long_outlined), selectedIcon: Icon(Icons.receipt_long_rounded), label: Text('明细')),
              NavigationRailDestination(icon: Icon(Icons.pie_chart_outline_rounded), selectedIcon: Icon(Icons.pie_chart_rounded), label: Text('报表')),
              NavigationRailDestination(icon: Icon(Icons.person_outline_rounded), selectedIcon: Icon(Icons.person_rounded), label: Text('我的')),
            ],
          ),
          Container(width: 1, color: scheme.outlineVariant.withValues(alpha: 0.35)),
          Expanded(child: Column(children: [
            Container(
              height: 68, padding: const EdgeInsets.symmetric(horizontal: 22), color: scheme.surface,
              child: Row(children: [
                ledgerSelector,
                const Spacer(),
                if (app.busy) const Padding(padding: EdgeInsets.only(right: 12), child: SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2))),
                IconButton(onPressed: () => app.reload(), tooltip: '刷新', icon: const Icon(Icons.refresh_rounded)),
                const SizedBox(width: 6),
                if (app.canEdit) FilledButton.icon(onPressed: () => showTransactionSheet(context), icon: const Icon(Icons.add_rounded, size: 19), label: const Text('记一笔'), style: FilledButton.styleFrom(minimumSize: const Size(0, 42), padding: const EdgeInsets.symmetric(horizontal: 16))),
                const SizedBox(width: 10),
                CircleAvatar(radius: 17, backgroundColor: scheme.primary.withValues(alpha: 0.12), child: Text((app.user?.displayName ?? '?').characters.first, style: TextStyle(color: scheme.primary, fontWeight: FontWeight.w800, fontSize: 14))),
              ]),
            ),
            Container(height: 1, color: scheme.outlineVariant.withValues(alpha: 0.3)),
            Expanded(child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 1080), child: IndexedStack(index: app.tabIndex, children: pages)))),
          ])),
        ]),
      );
    }

    return Scaffold(
      appBar: AppBar(
        titleSpacing: 14,
        title: Row(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 32), const SizedBox(width: 10), Flexible(child: ledgerSelector)]),
        actions: [
          if (app.busy) const Padding(padding: EdgeInsets.only(right: 6), child: SizedBox(width: 17, height: 17, child: CircularProgressIndicator(strokeWidth: 2))),
          IconButton(onPressed: () => app.reload(), icon: const Icon(Icons.refresh_rounded)),
          const SizedBox(width: 4),
        ],
      ),
      body: IndexedStack(index: app.tabIndex, children: pages),
      floatingActionButtonLocation: FloatingActionButtonLocation.endFloat,
      floatingActionButton: app.canEdit ? FloatingActionButton.extended(
        onPressed: () => showTransactionSheet(context),
        backgroundColor: scheme.primary, foregroundColor: Colors.white,
        icon: const Icon(Icons.add_rounded), label: const Text('记一笔', style: TextStyle(fontWeight: FontWeight.w700)),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(18)),
      ) : null,
      bottomNavigationBar: BottomAppBar(
        height: 68, padding: EdgeInsets.zero, color: scheme.surface, surfaceTintColor: Colors.transparent, elevation: 0, notchMargin: 0,
        child: Row(children: [
          for (final item in const [[0, Icons.home_rounded, Icons.home_outlined, '概览'], [1, Icons.receipt_long_rounded, Icons.receipt_long_outlined, '明细'], [2, Icons.pie_chart_rounded, Icons.pie_chart_outline_rounded, '报表'], [3, Icons.person_rounded, Icons.person_outline_rounded, '我的']])
            Expanded(child: InkWell(
              onTap: () => onSelectTab(item[0] as int),
              child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
                Icon(app.tabIndex == item[0] ? item[1] as IconData : item[2] as IconData, size: 23, color: app.tabIndex == item[0] ? scheme.primary : scheme.onSurfaceVariant.withValues(alpha: 0.7)),
                const SizedBox(height: 3),
                Text(item[3] as String, style: TextStyle(fontSize: 11, fontWeight: app.tabIndex == item[0] ? FontWeight.w700 : FontWeight.w500, color: app.tabIndex == item[0] ? scheme.primary : scheme.onSurfaceVariant.withValues(alpha: 0.8))),
              ]),
            )),
        ]),
      ),
    );
  }
}

class _LedgerSelector extends StatelessWidget {
  final AppState app;
  final VoidCallback onCreate;
  const _LedgerSelector({required this.app, required this.onCreate});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return PopupMenuButton<String>(
      tooltip: '切换账本',
      position: PopupMenuPosition.under,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      onSelected: (value) async {
        if (value == '__create__') { onCreate(); return; }
        final target = app.ledgers.where((l) => l.id == value).firstOrNull;
        if (target != null && target.id != app.ledger?.id) await app.selectLedger(target);
      },
      itemBuilder: (ctx) => [
        for (final l in app.ledgers) PopupMenuItem(value: l.id, child: Row(children: [Icon(l.id == app.ledger?.id ? Icons.check_circle_rounded : Icons.menu_book_outlined, size: 18, color: l.id == app.ledger?.id ? scheme.primary : scheme.onSurfaceVariant), const SizedBox(width: 8), Expanded(child: Text(l.name)), Text(roleLabel(l.role), style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant))])),
        const PopupMenuDivider(),
        const PopupMenuItem(value: '__create__', child: Row(children: [Icon(Icons.add_rounded, size: 18), SizedBox(width: 8), Text('新建账本')])),
      ],
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 7),
        decoration: BoxDecoration(color: scheme.primary.withValues(alpha: 0.08), borderRadius: BorderRadius.circular(12)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Flexible(child: Text(app.ledger?.name ?? '选择账本', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14.5, fontWeight: FontWeight.w800, color: scheme.onSurface))),
          const SizedBox(width: 3),
          Icon(Icons.expand_more_rounded, size: 18, color: scheme.onSurfaceVariant),
        ]),
      ),
    );
  }
}

class NoLedgerPage extends StatefulWidget {
  const NoLedgerPage({super.key});
  @override
  State<NoLedgerPage> createState() => _NoLedgerPageState();
}

class _NoLedgerPageState extends State<NoLedgerPage> {
  final _name = TextEditingController();
  bool _saving = false;
  String? _error;
  @override
  void dispose() { _name.dispose(); super.dispose(); }
  Future<void> _create() async {
    final app = AppScope.read(context);
    if (_name.text.trim().isEmpty) { setState(() => _error = '请输入账本名称'); return; }
    setState(() { _saving = true; _error = null; });
    try { await app.createLedger(_name.text.trim()); } on ApiException catch (e) { if (mounted) setState(() => _error = e.message); } catch (e) { if (mounted) setState(() => _error = e.toString()); } finally { if (mounted) setState(() => _saving = false); }
  }
  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    return Scaffold(
      body: SafeArea(child: Center(child: SingleChildScrollView(padding: const EdgeInsets.all(24), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 460), child: Column(mainAxisSize: MainAxisSize.min, children: [
        const AppLogo(size: 64),
        const SizedBox(height: 16),
        Text('欢迎，${app.user?.displayName ?? ''}', style: const TextStyle(fontSize: 24, fontWeight: FontWeight.w900)),
        const SizedBox(height: 6),
        Text('创建你的第一个账本，开始“合厘不差”的记账生活', style: TextStyle(fontSize: 13.5, color: scheme.onSurfaceVariant), textAlign: TextAlign.center),
        const SizedBox(height: 24),
        AppCard(padding: const EdgeInsets.all(20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          TextField(controller: _name, autofocus: true, onSubmitted: (_) => _create(), decoration: const InputDecoration(labelText: '账本名称', hintText: '例如：我的日常账本', prefixIcon: Icon(Icons.menu_book_outlined))),
          if (_error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(_error!, style: const TextStyle(color: Color(0xFFDC2626), fontSize: 12.5))),
          const SizedBox(height: 14),
          FilledButton(onPressed: _saving ? null : _create, child: _saving ? const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white)) : const Text('创建账本')),
        ])),
        const SizedBox(height: 16),
        Text('自托管 · 数据属于你 · 账户、分类、预算、借贷、报销全部免费', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant), textAlign: TextAlign.center),
        const SizedBox(height: 14),
        TextButton(onPressed: () async { final ok = await confirmDialog(context, title: '退出登录？', message: '清除本机登录凭证。', confirmLabel: '退出'); if (ok) await app.logout(); }, child: const Text('退出登录')),
      ]))))),
    );
  }
}
