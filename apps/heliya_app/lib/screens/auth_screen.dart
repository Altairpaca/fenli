import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../state.dart';
import '../widgets.dart';

class AuthScreen extends StatefulWidget {
  const AuthScreen({super.key});
  @override
  State<AuthScreen> createState() => _AuthScreenState();
}

class _AuthScreenState extends State<AuthScreen> {
  late final TextEditingController _server;
  final _username = TextEditingController();
  final _password = TextEditingController();
  final _displayName = TextEditingController();
  bool _register = false;
  bool _obscure = true;
  bool _showServer = false;
  bool _loading = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _server = TextEditingController(text: AppState.defaultServer);
  }

  @override
  void dispose() {
    _server.dispose(); _username.dispose(); _password.dispose(); _displayName.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final app = AppScope.read(context);
    final username = _username.text.trim();
    final password = _password.text;
    if (username.isEmpty || password.isEmpty) {
      setState(() => _error = '请输入用户名和密码');
      return;
    }
    setState(() { _loading = true; _error = null; });
    try {
      await app.authenticate(serverUrl: _server.text.trim(), username: username, password: password, register: _register, displayName: _displayName.text.trim().isEmpty ? null : _displayName.text.trim());
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final wide = MediaQuery.of(context).size.width >= 900;
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 980),
              child: wide
                  ? Row(crossAxisAlignment: CrossAxisAlignment.center, children: [
                      Expanded(child: _brandPanel(context)),
                      const SizedBox(width: 48),
                      SizedBox(width: 420, child: _formCard(context)),
                    ])
                  : Column(mainAxisSize: MainAxisSize.min, children: [
                      const SizedBox(height: 12),
                      Row(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 52), const SizedBox(width: 14), Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                        Text('合厘 Heliya', style: TextStyle(fontSize: 28, fontWeight: FontWeight.w900, color: scheme.onSurface, letterSpacing: -0.5)),
                        Text('合厘不差，账本自由', style: TextStyle(fontSize: 13, color: scheme.onSurfaceVariant, fontWeight: FontWeight.w500)),
                      ])]),
                      const SizedBox(height: 28),
                      _formCard(context),
                    ]),
            ),
          ),
        ),
      ),
    );
  }

  Widget _brandPanel(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
      Row(children: [const AppLogo(size: 56), const SizedBox(width: 14), Text('合厘 Heliya', style: TextStyle(fontSize: 32, fontWeight: FontWeight.w900, letterSpacing: -0.6, color: scheme.onSurface))]),
      const SizedBox(height: 28),
      Text('每一分，都算数。', style: TextStyle(fontSize: 36, fontWeight: FontWeight.w900, height: 1.2, color: scheme.onSurface, letterSpacing: -1)),
      const SizedBox(height: 14),
      Text('开源、本地优先、可自部署的多端记账平台。\n数据属于你，账本自由迁。', style: TextStyle(fontSize: 16, height: 1.7, color: scheme.onSurfaceVariant)),
      const SizedBox(height: 28),
      Wrap(spacing: 10, runSpacing: 10, children: const [
        _FeaturePill(icon: Icons.lock_outline_rounded, text: '自托管 · 数据自持'),
        _FeaturePill(icon: Icons.account_balance_wallet_outlined, text: '多账本 · 复式记账'),
        _FeaturePill(icon: Icons.receipt_long_outlined, text: '借贷 · 报销 · 全免费'),
        _FeaturePill(icon: Icons.devices_rounded, text: 'Android · iOS · Windows · Web'),
      ]),
    ]);
  }

  Widget _formCard(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return AppCard(
      padding: const EdgeInsets.all(24),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Text(_register ? '创建账号' : '欢迎回来', style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800)),
        const SizedBox(height: 6),
        Text(_register ? '注册后即可创建账本，或加入家人的共享账本' : '登录到你的自托管合厘实例', style: TextStyle(fontSize: 13.5, color: scheme.onSurfaceVariant)),
        const SizedBox(height: 20),
        if (_register) ...[
          TextField(controller: _displayName, textInputAction: TextInputAction.next, decoration: const InputDecoration(labelText: '显示名称（可选）', prefixIcon: Icon(Icons.badge_outlined))),
          const SizedBox(height: 12),
        ],
        TextField(controller: _username, textInputAction: TextInputAction.next, autocorrect: false, decoration: const InputDecoration(labelText: '用户名', prefixIcon: Icon(Icons.person_outline_rounded))),
        const SizedBox(height: 12),
        TextField(
          controller: _password, obscureText: _obscure, onSubmitted: (_) => _submit(),
          decoration: InputDecoration(labelText: '密码', prefixIcon: const Icon(Icons.lock_outline_rounded), suffixIcon: IconButton(onPressed: () => setState(() => _obscure = !_obscure), icon: Icon(_obscure ? Icons.visibility_outlined : Icons.visibility_off_outlined))),
        ),
        const SizedBox(height: 10),
        Row(children: [
          Icon(Icons.dns_outlined, size: 16, color: scheme.onSurfaceVariant),
          TextButton(onPressed: () => setState(() => _showServer = !_showServer), child: Text(_showServer ? '隐藏服务器设置' : '服务器设置（自托管地址）')),
        ]),
        if (_showServer) ...[
          TextField(controller: _server, keyboardType: TextInputType.url, autocorrect: false, decoration: const InputDecoration(labelText: '服务器地址', hintText: 'https://heliya.example.com 或 http://192.168.1.10:8787', prefixIcon: Icon(Icons.cloud_outlined))),
          const SizedBox(height: 8),
          Text('Web 端默认连接当前站点；移动端/桌面端请填写自托管服务器地址。', style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant)),
          const SizedBox(height: 8),
        ],
        if (_error != null) ...[
          const SizedBox(height: 6),
          Container(padding: const EdgeInsets.all(12), decoration: BoxDecoration(color: const Color(0xFFDC2626).withValues(alpha: 0.08), borderRadius: BorderRadius.circular(12)), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            const Icon(Icons.error_outline_rounded, size: 18, color: Color(0xFFDC2626)),
            const SizedBox(width: 8),
            Expanded(child: Text(_error!, style: const TextStyle(color: Color(0xFFB91C1C), fontSize: 13, height: 1.4))),
          ])),
        ],
        const SizedBox(height: 18),
        FilledButton(
          onPressed: _loading ? null : _submit,
          child: Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: _loading ? const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white)) : Text(_register ? '注册并开始' : '登录', style: const TextStyle(fontSize: 16))),
        ),
        const SizedBox(height: 8),
        TextButton(
          onPressed: _loading ? null : () => setState(() { _register = !_register; _error = null; }),
          child: Text(_register ? '已有账号？去登录' : '还没有账号？创建一个'),
        ),
        const SizedBox(height: 4),
        Text('合厘是开源项目，服务器由你或组织自行托管；注册与账本数据只保存在你填写的服务器上。', style: TextStyle(fontSize: 11.5, height: 1.5, color: scheme.onSurfaceVariant), textAlign: TextAlign.center),
      ]),
    );
  }
}

class _FeaturePill extends StatelessWidget {
  final IconData icon;
  final String text;
  const _FeaturePill({required this.icon, required this.text});
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      decoration: BoxDecoration(color: scheme.surface, borderRadius: BorderRadius.circular(14), border: Border.all(color: scheme.outlineVariant.withValues(alpha: 0.4))),
      child: Row(mainAxisSize: MainAxisSize.min, children: [Icon(icon, size: 16, color: scheme.primary), const SizedBox(width: 7), Text(text, style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600))]),
    );
  }
}
