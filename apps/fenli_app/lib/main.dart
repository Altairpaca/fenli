import 'package:material_ui/material_ui.dart';

import 'screens/auth_screen.dart';
import 'screens/home_shell.dart';
import 'state.dart';
import 'theme.dart';
import 'widgets.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const FenliApp());
}

class FenliApp extends StatefulWidget {
  const FenliApp({super.key});
  @override
  State<FenliApp> createState() => _FenliAppState();
}

class _FenliAppState extends State<FenliApp> {
  late final AppState _app;
  @override
  void initState() {
    super.initState();
    _app = AppState();
    _app.init();
  }
  @override
  void dispose() {
    _app.dispose();
    super.dispose();
  }
  @override
  Widget build(BuildContext context) {
    return AppScope(
      state: _app,
      child: MaterialApp(
        title: '分厘 Fenli',
        debugShowCheckedModeBanner: false,
        theme: buildTheme(Brightness.light),
        darkTheme: buildTheme(Brightness.dark),
        themeMode: ThemeMode.system,
        home: const _RootGate(),
      ),
    );
  }
}

class _RootGate extends StatelessWidget {
  const _RootGate();
  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    if (!app.initialized) {
      return Scaffold(body: Center(child: Column(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 64), const SizedBox(height: 18), Text('分厘 Fenli', style: TextStyle(fontSize: 22, fontWeight: FontWeight.w800)), const SizedBox(height: 6), Text('分厘不差，账本自由', style: TextStyle(fontSize: 13, color: Colors.grey)), const SizedBox(height: 18), const SizedBox(width: 22, height: 22, child: CircularProgressIndicator(strokeWidth: 2.4))])));
    }
    if (app.user == null) return const AuthScreen();
    return const HomeShell();
  }
}
