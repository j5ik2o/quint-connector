// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:flutter/widgets.dart';

import 'inventory.dart';

/// Shows the stock of one product.
class StockText extends StatelessWidget {
  const StockText({super.key, required this.inventory, required this.product});

  final Inventory inventory;
  final String product;

  @override
  Widget build(BuildContext context) =>
      Text('$product: ${inventory.available(product)} of ${inventory.onHand(product)} available');
}
