import 'package:material_ui/material_ui.dart';

import 'screens/auth_screen.dart';
import 'screens/home_shell.dart';
import 'state.dart';
import 'theme.dart';
import 'widgets.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const HeliyaApp());
}

class HeliyaApp extends StatefulWidget {
  const HeliyaApp({super.key});
  @override
  State<HeliyaApp> createState() => _HeliyaAppState();
}

class _HeliyaAppState extends State<HeliyaApp> {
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
        title: '合厘 Heliya',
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
      return Scaffold(body: Center(child: Column(mainAxisSize: MainAxisSize.min, children: [const AppLogo(size: 64), const SizedBox(height: 18), Text('合厘 Heliya', style: TextStyle(fontSize: 22, fontWeight: FontWeight.w800)), const SizedBox(height: 6), Text('合厘不差，账本自由', style: TextStyle(fontSize: 13, color: Colors.grey)), const SizedBox(height: 18), const SizedBox(width: 22, height: 22, child: CircularProgressIndicator(strokeWidth: 2.4))])));
    }
    if (app.user == null) return const AuthScreen();
    return const HomeShell();
  }
}
