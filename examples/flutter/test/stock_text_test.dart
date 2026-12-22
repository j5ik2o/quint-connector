// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:inventory/inventory.dart';
import 'package:inventory/stock_text.dart';

void main() {
  testWidgets('shows how many units are available', (tester) async {
    final inventory = Inventory()
      ..receive('mouse', 3)
      ..reserve('r1', 'mouse', 1);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: StockText(inventory: inventory, product: 'mouse'),
      ),
    );
    expect(find.text('mouse: 2 of 3 available'), findsOneWidget);
  });
}
