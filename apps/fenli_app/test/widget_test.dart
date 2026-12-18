import 'package:fenli/main.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  testWidgets('app boots to login screen', (WidgetTester tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const FenliApp());
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('分厘 Fenli'), findsWidgets);
  });
}
