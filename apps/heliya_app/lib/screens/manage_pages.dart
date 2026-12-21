import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../api.dart';
import '../models.dart';
import '../state.dart';
import '../theme.dart';
import '../widgets.dart';

// ===========================================================================
// Accounts & Categories
// ===========================================================================

class AccountsCategoriesPage extends StatefulWidget {
  const AccountsCategoriesPage({super.key});
  @override
  State<AccountsCategoriesPage> createState() => _AccountsCategoriesPageState();
}

class _AccountsCategoriesPageState extends State<AccountsCategoriesPage> {
  String _tab = 'accounts';

  Future<void> _editAccount(AppState app, {Account? account}) async {
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final name = TextEditingController(text: account?.name ?? '');
    final opening = TextEditingController(text: account == null ? '0' : formatMinor(account.openingBalanceMinor, currency: currency, symbol: false).replaceAll(',', ''));
    String subtype = account?.subtype ?? 'debit_card';
    bool archived = account?.archived ?? false;
    String? error;
    var saving = false;
    const subtypes = ['cash', 'debit_card', 'credit_card', 'e_wallet', 'receivable', 'payable', 'investment', 'other'];
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: Text(account == null ? '新增账户' : '编辑账户'),
        content: SizedBox(width: 380, child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          TextField(controller: name, autofocus: true, decoration: const InputDecoration(labelText: '账户名称', hintText: '例如：招商银行卡')),
          const SizedBox(height: 10),
          DropdownButtonFormField<String>(
            initialValue: subtype,
            decoration: const InputDecoration(labelText: '账户类型'),
            items: subtypes.map((s) => DropdownMenuItem(value: s, child: Text('${subtypeLabel(s)}${const ['cash','debit_card','e_wallet','receivable','investment','other'].contains(s) ? ' · 资产' : ' · 负债'}'))).toList(),
            onChanged: saving ? null : (v) => setState(() => subtype = v ?? subtype),
          ),
          const SizedBox(height: 10),
          TextField(controller: opening, keyboardType: const TextInputType.numberWithOptions(decimal: true, signed: true), decoration: const InputDecoration(labelText: '期初余额', prefixText: '¥ ', helperText: '信用卡欠款请填负数，例如 -500；日常账户可填 0')),
          if (account != null) ...[
            const SizedBox(height: 6),
            SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('归档账户'), subtitle: const Text('归档后不再出现在记账选项里，历史数据保留', style: TextStyle(fontSize: 12)), value: archived, onChanged: saving ? null : (v) => setState(() => archived = v)),
          ],
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ]))),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (name.text.trim().isEmpty) throw const FormatException('请填写账户名称');
              final openingMinor = parseAmountToMinor(opening.text.trim().isEmpty ? '0' : opening.text, currency: currency);
              if (account == null) {
                await app.addAccount({'name': name.text.trim(), 'subtype': subtype, 'opening_balance_minor': openingMinor});
              } else {
                await app.editAccount(account.id, {'name': name.text.trim(), 'subtype': subtype, 'opening_balance_minor': openingMinor, 'archived': archived});
              }
              if (ctx.mounted) Navigator.pop(ctx);
              if (mounted) showToast(context, account == null ? '账户已创建' : '账户已更新');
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
    name.dispose(); opening.dispose();
  }

  Future<void> _editCategory(AppState app, {Category? category}) async {
    final name = TextEditingController(text: category?.name ?? '');
    String kind = category?.kind ?? 'expense';
    bool archived = category?.archived ?? false;
    String? error;
    var saving = false;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: Text(category == null ? '新增分类' : '编辑分类'),
        content: SizedBox(width: 360, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (category == null) ...[
            SegmentedButton<String>(
              segments: const [ButtonSegment(value: 'expense', label: Text('支出分类')), ButtonSegment(value: 'income', label: Text('收入分类'))],
              selected: {kind}, onSelectionChanged: saving ? null : (v) => setState(() => kind = v.first), showSelectedIcon: false,
            ),
            const SizedBox(height: 12),
          ],
          TextField(controller: name, autofocus: true, decoration: const InputDecoration(labelText: '分类名称', hintText: '例如：宠物')),
          if (category != null && !category.isSystem) ...[
            const SizedBox(height: 6),
            SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('归档分类'), subtitle: const Text('归档后不可用于新记账，历史数据保留', style: TextStyle(fontSize: 12)), value: archived, onChanged: saving ? null : (v) => setState(() => archived = v)),
          ],
          if (category?.isSystem == true) Padding(padding: const EdgeInsets.only(top: 8), child: Text('系统分类由借贷/报销流程自动使用，不能重命名或归档。', style: TextStyle(fontSize: 12, color: Theme.of(ctx).colorScheme.onSurfaceVariant))),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ])),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          if (category?.isSystem != true) FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (name.text.trim().isEmpty) throw const FormatException('请填写分类名称');
              if (category == null) {
                await app.addCategory({'name': name.text.trim(), 'kind': kind});
              } else {
                await app.editCategory(category.id, {'name': name.text.trim(), 'archived': archived});
              }
              if (ctx.mounted) Navigator.pop(ctx);
              if (mounted) showToast(context, category == null ? '分类已创建' : '分类已更新');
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
    name.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final userAccts = app.accounts.where((a) => !a.isSystem).toList()..sort((a, b) => (a.archived ? 1 : 0).compareTo(b.archived ? 1 : 0));
    final expenseCats = app.categories.where((c) => c.kind == 'expense' && !c.archived).toList();
    final incomeCats = app.categories.where((c) => c.kind == 'income' && !c.archived).toList();
    final balanceMap = {for (final b in app.summary?.balances ?? <AccountBalance>[]) b.accountId: b.balanceMinor};
    return Scaffold(
      appBar: PreferredSize(preferredSize: const Size.fromHeight(68), child: PageHeader(title: '账户与分类', subtitle: '管理你的资金账户与收支分类', actions: [
        if (app.canEdit) IconButton(
          tooltip: _tab == 'accounts' ? '新增账户' : '新增分类',
          onPressed: () => _tab == 'accounts' ? _editAccount(app) : _editCategory(app),
          icon: const Icon(Icons.add_rounded), style: IconButton.styleFrom(backgroundColor: scheme.primary, foregroundColor: Colors.white),
        ),
      ])),
      body: Column(children: [
        Padding(padding: const EdgeInsets.fromLTRB(20, 0, 20, 8), child: SegmentedButton<String>(
          segments: const [ButtonSegment(value: 'accounts', label: Text('资金账户'), icon: Icon(Icons.account_balance_wallet_outlined, size: 16)), ButtonSegment(value: 'categories', label: Text('收支分类'), icon: Icon(Icons.sell_outlined, size: 16))],
          selected: {_tab}, onSelectionChanged: (v) => setState(() => _tab = v.first), showSelectedIcon: false,
        )),
        Expanded(child: _tab == 'accounts'
          ? ListView(padding: const EdgeInsets.fromLTRB(20, 8, 20, 40), children: [
              if (userAccts.isEmpty) EmptyState(icon: Icons.account_balance_wallet_outlined, title: '还没有账户', subtitle: '添加现金、银行卡、微信/支付宝或信用卡账户', actionLabel: app.canEdit ? '新增账户' : null, onAction: app.canEdit ? () => _editAccount(app) : null)
              else for (final a in userAccts) Padding(padding: const EdgeInsets.only(bottom: 10), child: AppCard(
                onTap: app.canEdit ? () => _editAccount(app, account: a) : null,
                padding: const EdgeInsets.all(14),
                child: Opacity(opacity: a.archived ? 0.55 : 1, child: Row(children: [
                  Container(width: 42, height: 42, decoration: BoxDecoration(color: (a.kind == 'liability' ? accentColor : seedColor).withValues(alpha: 0.12), borderRadius: BorderRadius.circular(13)), child: Icon(a.subtype == 'credit_card' ? Icons.credit_card_rounded : (a.subtype == 'e_wallet' ? Icons.phone_iphone_rounded : Icons.account_balance_wallet_outlined), color: a.kind == 'liability' ? accentColor : seedColor)),
                  const SizedBox(width: 12),
                  Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Row(children: [Flexible(child: Text(a.name, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 14.5))), if (a.archived) const Padding(padding: EdgeInsets.only(left: 6), child: Text('已归档', style: TextStyle(fontSize: 11, color: Colors.grey)))]),
                    const SizedBox(height: 2),
                    Text('${subtypeLabel(a.subtype)} · ${a.kind == 'liability' ? '负债' : '资产'} · 期初 ${formatMinor(a.openingBalanceMinor, currency: currency)}', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
                  ])),
                  const SizedBox(width: 8),
                  Text(formatMinor(balanceMap[a.id] ?? a.openingBalanceMinor, currency: currency), style: TextStyle(fontWeight: FontWeight.w800, fontSize: 15, color: (balanceMap[a.id] ?? 0) < 0 ? expenseColor : scheme.onSurface)),
                ])),
              )),
              const SizedBox(height: 8),
              Center(child: Text('资产账户可用于借贷放款/还款与账单导入；信用卡等负债账户余额为负表示欠款。', textAlign: TextAlign.center, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
            ])
          : ListView(padding: const EdgeInsets.fromLTRB(20, 8, 20, 40), children: [
              const SectionTitle(title: '支出分类'),
              Wrap(spacing: 10, runSpacing: 10, children: [
                for (final c in expenseCats) InkWell(borderRadius: BorderRadius.circular(14), onTap: app.canEdit && !c.isSystem ? () => _editCategory(app, category: c) : () { showToast(context, c.isSystem ? '系统分类由系统自动使用' : '当前角色无法编辑分类'); }, child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
                  decoration: BoxDecoration(color: scheme.surface, borderRadius: BorderRadius.circular(14), border: Border.all(color: scheme.outlineVariant.withValues(alpha: 0.35))),
                  child: Row(mainAxisSize: MainAxisSize.min, children: [CategoryBadge(name: c.name, size: 28), const SizedBox(width: 8), Text(c.name, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5)), if (c.isSystem) const Padding(padding: EdgeInsets.only(left: 5), child: Icon(Icons.auto_awesome_outlined, size: 12, color: Colors.grey))]),
                )),
              ]),
              const SizedBox(height: 18),
              const SectionTitle(title: '收入分类'),
              Wrap(spacing: 10, runSpacing: 10, children: [
                for (final c in incomeCats) InkWell(borderRadius: BorderRadius.circular(14), onTap: app.canEdit && !c.isSystem ? () => _editCategory(app, category: c) : () { showToast(context, c.isSystem ? '系统分类由系统自动使用' : '当前角色无法编辑分类'); }, child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
                  decoration: BoxDecoration(color: scheme.surface, borderRadius: BorderRadius.circular(14), border: Border.all(color: scheme.outlineVariant.withValues(alpha: 0.35))),
                  child: Row(mainAxisSize: MainAxisSize.min, children: [CategoryBadge(name: c.name, kind: 'income', size: 28), const SizedBox(width: 8), Text(c.name, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5)), if (c.isSystem) const Padding(padding: EdgeInsets.only(left: 5), child: Icon(Icons.auto_awesome_outlined, size: 12, color: Colors.grey))]),
                )),
              ]),
              const SizedBox(height: 12),
              Center(child: Text('点击分类可重命名或归档；归档不影响历史交易。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant))),
            ])),
      ]),
    );
  }
}

// ===========================================================================
// Members & Roles
// ===========================================================================

class MembersPage extends StatelessWidget {
  const MembersPage({super.key});

  Future<void> _addMember(BuildContext context, AppState app) async {
    final username = TextEditingController();
    final admin = app.myRole == 'admin';
    String role = 'editor';
    String? error;
    var saving = false;
    final roles = ['editor', 'approver', 'viewer', 'auditor', if (!admin) 'admin'];
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: const Text('添加成员'),
        content: SizedBox(width: 360, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          TextField(controller: username, autofocus: true, decoration: const InputDecoration(labelText: '对方用户名', hintText: '对方需先在本实例注册账号', prefixIcon: Icon(Icons.person_add_alt_1_outlined))),
          const SizedBox(height: 10),
          DropdownButtonFormField<String>(
            initialValue: role,
            decoration: const InputDecoration(labelText: '角色'),
            items: roles.map((r) => DropdownMenuItem(value: r, child: Text(roleLabel(r)))).toList(),
            onChanged: saving ? null : (v) => setState(() => role = v ?? role),
          ),
          const SizedBox(height: 8),
          Text('记账员可记账与管理账户分类；审批人负责报销审批；只读/审计只能查看或审计；管理员可管理成员与账本设置。', style: TextStyle(fontSize: 12, color: Theme.of(ctx).colorScheme.onSurfaceVariant)),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(error!, style: const TextStyle(color: expenseColor, fontSize: 12.5))),
        ])),
        actions: [
          TextButton(onPressed: saving ? null : () => Navigator.pop(ctx), child: const Text('取消')),
          FilledButton(onPressed: saving ? null : () async {
            setState(() { saving = true; error = null; });
            try {
              if (username.text.trim().isEmpty) throw const FormatException('请输入用户名');
              await app.addMember(username.text.trim(), role);
              if (ctx.mounted) Navigator.pop(ctx);
              if (context.mounted) showToast(context, '成员已添加');
            } on FormatException catch (e) {
              setState(() { saving = false; error = e.message; });
            } on ApiException catch (e) {
              setState(() { saving = false; error = e.message; });
            } catch (e) {
              setState(() { saving = false; error = e.toString(); });
            }
          }, child: const Text('添加')),
        ],
      )),
    );
    username.dispose();
  }

  Future<void> _manageMember(BuildContext context, AppState app, Member m) async {
    final scheme = Theme.of(context).colorScheme;
    final meId = app.user?.id;
    final action = await showModalBottomSheet<String>(
      context: context,
      builder: (ctx) => SafeArea(child: Padding(padding: const EdgeInsets.fromLTRB(20, 4, 20, 16), child: Column(mainAxisSize: MainAxisSize.min, children: [
        ListTile(leading: CircleAvatar(backgroundColor: scheme.primary.withValues(alpha: 0.12), child: Text(m.displayName.characters.first, style: TextStyle(color: scheme.primary, fontWeight: FontWeight.w800))), title: Text(m.displayName), subtitle: Text('@${m.username} · ${roleLabel(m.role)}')),
        const Divider(),
        if (app.canManageMembers && m.role != 'owner' && m.role != 'admin' || (app.isOwner && m.role != 'owner')) ...[
          ListTile(leading: const Icon(Icons.manage_accounts_outlined), title: const Text('更改角色'), onTap: () => Navigator.pop(ctx, 'role')),
        ],
        if (app.isOwner && m.userId != meId && m.role != 'owner') ListTile(leading: const Icon(Icons.workspace_premium_outlined), title: const Text('转移所有权'), onTap: () => Navigator.pop(ctx, 'transfer')),
        if (app.canManageMembers && m.userId != meId && m.role != 'owner' && !(app.myRole == 'admin' && m.role == 'admin')) ListTile(leading: const Icon(Icons.person_remove_outlined, color: expenseColor), title: const Text('移除成员', style: TextStyle(color: expenseColor)), onTap: () => Navigator.pop(ctx, 'remove')),
        const SizedBox(height: 4),
        OutlinedButton(onPressed: () => Navigator.pop(ctx), child: const Text('取消')),
      ]))),
    );
    if (!context.mounted || action == null) return;
    if (action == 'role') {
      String role = m.role;
      final admin = app.myRole == 'admin';
      final roles = ['editor', 'approver', 'viewer', 'auditor', if (!admin) 'admin'];
      await showDialog<void>(context: context, builder: (ctx) => StatefulBuilder(builder: (ctx, setState) => AlertDialog(
        title: Text('更改 ${m.displayName} 的角色'),
        content: DropdownButtonFormField<String>(initialValue: role, items: roles.map((r) => DropdownMenuItem(value: r, child: Text(roleLabel(r)))).toList(), onChanged: (v) => setState(() => role = v ?? role)),
        actions: [TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('取消')), FilledButton(onPressed: () async {
          try { await app.updateMember(m.userId, role); if (ctx.mounted) Navigator.pop(ctx); if (context.mounted) showToast(context, '角色已更新'); } on ApiException catch (e) { if (context.mounted) showToast(context, e.message, error: true); }
        }, child: const Text('保存'))],
      )));
    } else if (action == 'remove') {
      final ok = await confirmDialog(context, title: '移除成员？', message: '移除后 @${m.username} 将无法访问该账本。', destructive: true, confirmLabel: '移除');
      if (!ok) return;
      try { await app.removeMember(m.userId); if (context.mounted) showToast(context, '成员已移除'); } on ApiException catch (e) { if (context.mounted) showToast(context, e.message, error: true); }
    } else if (action == 'transfer') {
      final ok = await confirmDialog(context, title: '转移账本所有权？', message: '所有权将转给 ${m.displayName}，你将成为管理员。此操作会立即生效。', confirmLabel: '确认转移', destructive: true);
      if (!ok) return;
      try { await app.transferOwnership(m.userId); if (context.mounted) showToast(context, '所有权已转移'); } on ApiException catch (e) { if (context.mounted) showToast(context, e.message, error: true); }
    }
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final meId = app.user?.id;
    return Scaffold(
      appBar: PreferredSize(preferredSize: const Size.fromHeight(68), child: PageHeader(title: '成员与角色', subtitle: '账本：${app.ledger?.name ?? ''} · 我的角色：${roleLabel(app.myRole)}', actions: [
        if (app.canManageMembers) IconButton(onPressed: () => _addMember(context, app), tooltip: '添加成员', icon: const Icon(Icons.person_add_alt_1_rounded), style: IconButton.styleFrom(backgroundColor: scheme.primary, foregroundColor: Colors.white)),
      ])),
      body: RefreshIndicator(
        onRefresh: () => app.reload(),
        child: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
          for (final m in app.members) Padding(padding: const EdgeInsets.only(bottom: 10), child: AppCard(
            onTap: () => _manageMember(context, app, m),
            padding: const EdgeInsets.all(14),
            child: Row(children: [
              CircleAvatar(radius: 22, backgroundColor: scheme.primary.withValues(alpha: 0.12), child: Text(m.displayName.characters.first, style: TextStyle(color: scheme.primary, fontWeight: FontWeight.w800, fontSize: 17))),
              const SizedBox(width: 12),
              Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [Flexible(child: Text(m.displayName, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 15))), if (m.userId == meId) const Padding(padding: EdgeInsets.only(left: 6), child: Text('（我）', style: TextStyle(fontSize: 12, color: Colors.grey)))]),
                const SizedBox(height: 2),
                Text('@${m.username}', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
              ])),
              StatusPill(label: roleLabel(m.role), color: m.role == 'owner' ? accentColor : seedColor),
              if (m.userId == meId || m.role == 'owner') const SizedBox(width: 4) else const Padding(padding: EdgeInsets.only(left: 4), child: Icon(Icons.chevron_right_rounded, size: 18, color: Colors.grey)),
            ]),
          )),
          const SizedBox(height: 8),
          AppCard(padding: const EdgeInsets.all(16), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(children: [Icon(Icons.info_outline_rounded, size: 17, color: scheme.primary), const SizedBox(width: 6), const Text('角色权限说明', style: TextStyle(fontWeight: FontWeight.w800, fontSize: 14))]),
            const SizedBox(height: 10),
            for (final entry in const [['所有者', '账本全部权限，可转移所有权和删除/归档'], ['管理员', '管理成员（不能改所有者）、账本设置、账户分类、导入导出'], ['记账员', '记一笔、转账、退款、账户分类、预算、借贷与报销到账登记'], ['审批人', '审批/驳回报销单；只读账本'], ['只读', '查看流水与报表'], ['审计员', '只读 + 查看审计日志与导出']])
              Padding(padding: const EdgeInsets.only(bottom: 6), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [SizedBox(width: 62, child: Text(entry[0], style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 12.5))), Expanded(child: Text(entry[1], style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant)))] )),
          ])),
        ]),
      ),
    );
  }
}

// ===========================================================================
// Import & Export
// ===========================================================================

class ImportExportPage extends StatefulWidget {
  const ImportExportPage({super.key});
  @override
  State<ImportExportPage> createState() => _ImportExportPageState();
}

class _ImportExportPageState extends State<ImportExportPage> {
  Uint8List? _bytes;
  String? _filename;
  Map<String, dynamic>? _preview;
  String? _accountId;
  String? _expenseCategoryId;
  String? _incomeCategoryId;
  bool _busy = false;
  String? _resultText;

  Future<void> _pickFile() async {
    try {
      final files = await FilePicker.pickFiles(type: FileType.custom, allowedExtensions: ['csv', 'xlsx', 'xls']);
      if (files.isEmpty) return;
      final f = files.first;
      final bytes = await f.readAsBytes();
      if (bytes.isEmpty) { if (mounted) showToast(context, '无法读取文件内容', error: true); return; }
      setState(() { _bytes = bytes; _filename = f.name; _preview = null; _resultText = null; });
      await _loadPreview();
    } catch (e) {
      if (mounted) showToast(context, '选择文件失败：$e', error: true);
    }
  }

  Future<void> _loadPreview() async {
    final app = AppScope.read(context);
    if (_bytes == null || _filename == null || app.ledger == null) return;
    setState(() { _busy = true; _resultText = null; });
    try {
      final p = await app.api.previewImport(app.ledger!.id, _filename!, _bytes!);
      if (mounted) setState(() => _preview = p);
    } on ApiException catch (e) {
      if (mounted) showToast(context, e.message, error: true);
    } catch (e) {
      if (mounted) showToast(context, '解析失败：$e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _commit() async {
    final app = AppScope.read(context);
    if (_bytes == null || _filename == null || _accountId == null) { showToast(context, '请先选择文件和导入账户', error: true); return; }
    setState(() => _busy = true);
    try {
      final r = await app.api.commitImport(app.ledger!.id, _filename!, _bytes!, accountId: _accountId!, defaultExpenseCategoryId: _expenseCategoryId, defaultIncomeCategoryId: _incomeCategoryId);
      await app.reload();
      if (!mounted) return;
      setState(() {
        _resultText = '导入完成：新增 ${r['imported']} 笔，跳过重复 ${r['skipped_duplicates']} 笔，忽略不计收支 ${r['skipped_neutral']} 笔，忽略失败 ${r['skipped_failed']} 笔。';
        _preview = null; _bytes = null; _filename = null;
      });
      showToast(context, '已导入 ${r['imported']} 笔交易');
    } on ApiException catch (e) {
      if (mounted) showToast(context, e.message, error: true);
    } catch (e) {
      if (mounted) showToast(context, '导入失败：$e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _export(String format) async {
    final app = AppScope.read(context);
    if (app.ledger == null) return;
    setState(() => _busy = true);
    try {
      final bytes = await app.api.exportLedger(app.ledger!.id, format);
      final filename = 'heliya-${app.ledger!.name}-${dateStr(DateTime.now())}.${format == 'csv' ? 'csv' : 'json'}';
      Uri? saved;
      try {
        saved = await FilePicker.saveFile(dialogTitle: '保存导出文件', fileName: filename, bytes: bytes, mimeType: format == 'csv' ? 'text/csv' : 'application/json');
      } catch (_) { saved = null; }
      if (!mounted) return;
      if (kIsWeb) {
        showToast(context, '已开始下载：$filename');
      } else if (saved == null) {
        await Clipboard.setData(ClipboardData(text: String.fromCharCodes(bytes)));
        if (mounted) showToast(context, '已取消保存，已将导出内容复制到剪贴板');
      } else {
        showToast(context, '已导出：$filename');
      }
    } on ApiException catch (e) {
      if (mounted) showToast(context, e.message, error: true);
    } catch (e) {
      if (mounted) showToast(context, '导出失败：$e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    final currency = app.ledger?.baseCurrency ?? 'CNY';
    final assets = app.assetAccounts;
    _accountId ??= assets.firstOrNull?.id;
    final rows = ((_preview?['rows'] as List?) ?? const []).cast<Map>();
    final dups = rows.where((r) => r['duplicate'] == true).length;
    return Scaffold(
      appBar: const PreferredSize(preferredSize: Size.fromHeight(68), child: PageHeader(title: '导入与导出', subtitle: '从支付宝 / 微信 / 其他账单迁移，随时带走你的数据')),
      body: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
        AppCard(padding: const EdgeInsets.all(18), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [Container(width: 36, height: 36, decoration: BoxDecoration(color: seedColor.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(11)), child: const Icon(Icons.upload_file_rounded, color: seedColor, size: 20)), const SizedBox(width: 10), const Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text('导入账单文件', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)), Text('支付宝 CSV / 微信 CSV·XLSX / 通用账单', style: TextStyle(fontSize: 12, color: Colors.grey))]))]),
          const SizedBox(height: 12),
          OutlinedButton.icon(onPressed: _busy ? null : _pickFile, icon: const Icon(Icons.folder_open_rounded, size: 18), label: Text(_filename == null ? '选择账单文件' : '已选择：$_filename（点击重新选择）')),
          if (_filename != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text('导出路径：支付宝 App → 我的 → 账单 → 右上角 … → 开具交易流水证明；微信 → 我 → 服务 → 钱包 → 账单 → 客服中心 → 下载账单（用于个人对账）。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant, height: 1.5))),
          if (_preview != null) ...[
            const SizedBox(height: 14),
            Divider(color: scheme.outlineVariant.withValues(alpha: 0.4)),
            const SizedBox(height: 8),
            Row(children: [Text('解析结果：${rows.length} 笔', style: const TextStyle(fontWeight: FontWeight.w800)), const SizedBox(width: 8), StatusPill(label: '来源 ${_preview!['source']}', color: seedColor), if (dups > 0) Padding(padding: const EdgeInsets.only(left: 6), child: StatusPill(label: '疑似重复 $dups', color: accentColor))]),
            if (((_preview!['warnings'] as List?) ?? const []).isNotEmpty) Padding(padding: const EdgeInsets.only(top: 6), child: Text('已跳过：不计收支 ${_preview!['skipped_neutral']} 笔、失败 ${_preview!['skipped_failed']} 笔；另有 ${(_preview!['warnings'] as List).length} 条提示。', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant))),
            const SizedBox(height: 10),
            DropdownButtonFormField<String>(
              initialValue: _accountId,
              decoration: const InputDecoration(labelText: '导入到账户', prefixIcon: Icon(Icons.account_balance_wallet_outlined)),
              items: assets.map((a) => DropdownMenuItem(value: a.id, child: Text('${a.name} · ${subtypeLabel(a.subtype)}'))).toList(),
              onChanged: _busy ? null : (v) => setState(() => _accountId = v),
            ),
            const SizedBox(height: 10),
            Row(children: [
              Expanded(child: DropdownButtonFormField<String?>(
                initialValue: _expenseCategoryId,
                isExpanded: true,
                decoration: const InputDecoration(labelText: '支出默认分类'),
                items: <DropdownMenuItem<String?>>[const DropdownMenuItem<String?>(value: null, child: Text('按规则/默认')), ...app.expenseCategories.map((c) => DropdownMenuItem<String?>(value: c.id, child: Text(c.name)))],
                onChanged: _busy ? null : (v) => setState(() => _expenseCategoryId = v),
              )),
              const SizedBox(width: 10),
              Expanded(child: DropdownButtonFormField<String?>(
                initialValue: _incomeCategoryId,
                isExpanded: true,
                decoration: const InputDecoration(labelText: '收入默认分类'),
                items: <DropdownMenuItem<String?>>[const DropdownMenuItem<String?>(value: null, child: Text('按规则/默认')), ...app.incomeCategories.map((c) => DropdownMenuItem<String?>(value: c.id, child: Text(c.name)))],
                onChanged: _busy ? null : (v) => setState(() => _incomeCategoryId = v),
              )),
            ]),
            const SizedBox(height: 12),
            Container(
              constraints: const BoxConstraints(maxHeight: 260),
              decoration: BoxDecoration(color: scheme.surfaceContainerHighest.withValues(alpha: 0.35), borderRadius: BorderRadius.circular(14)),
              child: ListView.builder(shrinkWrap: true, padding: const EdgeInsets.symmetric(vertical: 4), itemCount: rows.length.clamp(0, 60), itemBuilder: (context, i) {
                final r = rows[i];
                final kind = r['kind'] == 'income' ? '收入' : (r['kind'] == 'refund' ? '退款' : '支出');
                return Padding(padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 5), child: Row(children: [
                  Text('${r['occurred_on']}', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant)),
                  const SizedBox(width: 8),
                  Expanded(child: Text('${r['payee'] ?? r['item'] ?? '—'}', maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600))),
                  if (r['duplicate'] == true) const StatusPill(label: '重复', color: accentColor),
                  const SizedBox(width: 6),
                  Text('$kind ${formatMinor((r['amount_minor'] as num?)?.toInt() ?? 0, currency: currency)}', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: r['kind'] == 'income' ? incomeColor : scheme.onSurface)),
                ]));
              }),
            ),
            if (rows.length > 60) Padding(padding: const EdgeInsets.only(top: 4), child: Text('仅预览前 60 笔，共 ${rows.length} 笔', style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant))),
            const SizedBox(height: 12),
            FilledButton.icon(onPressed: _busy ? null : _commit, icon: _busy ? const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white)) : const Icon(Icons.download_done_rounded, size: 18), label: Text(dups > 0 ? '导入（自动跳过 $dups 笔重复）' : '确认导入 ${rows.length} 笔')),
          ],
          if (_busy) const Padding(padding: EdgeInsets.only(top: 12), child: LinearProgressIndicator(minHeight: 2)),
        ])),
        if (_resultText != null) Padding(padding: const EdgeInsets.only(top: 12), child: AppCard(color: incomeColor.withValues(alpha: 0.08), padding: const EdgeInsets.all(14), child: Row(children: [const Icon(Icons.check_circle_outline_rounded, color: incomeColor), const SizedBox(width: 10), Expanded(child: Text(_resultText!, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)))]))),
        const SizedBox(height: 14),
        AppCard(padding: const EdgeInsets.all(18), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [Container(width: 36, height: 36, decoration: BoxDecoration(color: accentColor.withValues(alpha: 0.12), borderRadius: BorderRadius.circular(11)), child: const Icon(Icons.file_download_outlined, color: accentColor, size: 20)), const SizedBox(width: 10), const Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text('导出与备份', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800)), Text('随时带走完整账本，不锁定用户', style: TextStyle(fontSize: 12, color: Colors.grey))]))]),
          const SizedBox(height: 12),
          Row(children: [
            Expanded(child: OutlinedButton.icon(onPressed: _busy ? null : () => _export('json'), icon: const Icon(Icons.archive_outlined, size: 18), label: const Text('JSON 完整备份'))),
            const SizedBox(width: 10),
            Expanded(child: OutlinedButton.icon(onPressed: _busy ? null : () => _export('csv'), icon: const Icon(Icons.table_chart_outlined, size: 18), label: const Text('CSV 表格导出'))),
          ]),
          const SizedBox(height: 8),
          Text('JSON 备份包含账本、账户、分类、交易分录、预算、借贷、报销与成员；Web 端由浏览器下载，移动端/桌面端保存到设备。', style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant, height: 1.5)),
        ])),
      ]),
    );
  }
}

// ===========================================================================
// Settings
// ===========================================================================

class SettingsPage extends StatelessWidget {
  const SettingsPage({super.key});
  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final scheme = Theme.of(context).colorScheme;
    return Scaffold(
      appBar: const PreferredSize(preferredSize: Size.fromHeight(68), child: PageHeader(title: '设置', subtitle: '账号、服务器与关于')),
      body: ListView(padding: const EdgeInsets.fromLTRB(20, 4, 20, 40), children: [
        AppCard(padding: const EdgeInsets.all(16), child: Row(children: [
          CircleAvatar(radius: 26, backgroundColor: scheme.primary.withValues(alpha: 0.12), child: Text((app.user?.displayName ?? '?').characters.first, style: TextStyle(color: scheme.primary, fontWeight: FontWeight.w800, fontSize: 20))),
          const SizedBox(width: 14),
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(app.user?.displayName ?? '', style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800)),
            const SizedBox(height: 2),
            Text('@${app.user?.username ?? ''}', style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant)),
          ])),
          StatusPill(label: roleLabel(app.myRole), color: seedColor),
        ])),
        const SizedBox(height: 14),
        AppCard(padding: const EdgeInsets.all(16), child: Column(children: [
          _SettingRow(icon: Icons.dns_outlined, title: '自托管服务器', value: app.serverUrl),
          const Divider(height: 20),
          _SettingRow(icon: Icons.menu_book_outlined, title: '当前账本', value: '${app.ledger?.name ?? '未选择'} · ${app.ledger?.baseCurrency ?? 'CNY'} · ${app.ledger?.timezone ?? ''}'),
          const Divider(height: 20),
          _SettingRow(icon: Icons.account_tree_outlined, title: '数据存储', value: '数据保存在你的自托管服务器 SQLite 数据库中，客户端不向第三方上传'),
        ])),
        const SizedBox(height: 14),
        AppCard(padding: const EdgeInsets.all(16), child: Column(children: [
          ListTile(contentPadding: EdgeInsets.zero, leading: const Icon(Icons.refresh_rounded), title: const Text('刷新账本数据'), subtitle: const Text('重新拉取账户、交易、预算、借贷与报销'), onTap: () async {
            try { await app.reload(); if (context.mounted) showToast(context, '数据已刷新'); } on ApiException catch (e) { if (context.mounted) showToast(context, e.message, error: true); }
          }),
          const Divider(height: 1),
          const ListTile(contentPadding: EdgeInsets.zero, leading: Icon(Icons.auto_stories_outlined), title: Text('关于合厘 Heliya'), subtitle: Text('v0.1.0 · 客户端 MPL-2.0 · 服务端 AGPL-3.0-or-later\n合厘不差，账本自由。原创开源项目，与随手记无关联。')),
          const Divider(height: 1),
          const ListTile(contentPadding: EdgeInsets.zero, leading: Icon(Icons.favorite_outline_rounded), title: Text('参与开源'), subtitle: Text('github.com/Altairpaca/heliya — 欢迎提交 Issue / PR，一起把付费功能做成免费开源。')),
        ])),
        const SizedBox(height: 14),
        OutlinedButton.icon(
          style: OutlinedButton.styleFrom(foregroundColor: expenseColor, side: BorderSide(color: expenseColor.withValues(alpha: 0.4))),
          onPressed: () async {
            final ok = await confirmDialog(context, title: '退出登录？', message: '本机保存的登录凭证将被清除；账本数据仍保留在服务器。', confirmLabel: '退出登录', destructive: true);
            if (ok && context.mounted) await app.logout();
          },
          icon: const Icon(Icons.logout_rounded, size: 18), label: const Text('退出登录'),
        ),
        const SizedBox(height: 16),
        Center(child: Text('合厘 Heliya · 本地优先 / 自托管 / 开源\n支持 Android · iOS · Windows · Web', textAlign: TextAlign.center, style: TextStyle(fontSize: 11.5, color: scheme.onSurfaceVariant, height: 1.6))),
      ]),
    );
  }
}

class _SettingRow extends StatelessWidget {
  final IconData icon;
  final String title, value;
  const _SettingRow({required this.icon, required this.title, required this.value});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Icon(icon, size: 20, color: scheme.onSurfaceVariant),
      const SizedBox(width: 12),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5)),
        const SizedBox(height: 2),
        Text(value, style: TextStyle(fontSize: 12.5, color: scheme.onSurfaceVariant, height: 1.4)),
      ])),
    ]);
  }
}
