# Inventory sample in Dart and Flutter

The Dart implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need Flutter with Dart 3.10 or later, and the `quint-connector` program. You do
not need Quint. Install `quint-connector` with a Rust toolchain:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

Then run the tests in this directory:

```
flutter test
```

If `quint-connector` is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to the path of the program.

| File | Content |
| ---- | ------- |
| `lib/inventory.dart` | The inventory. Ordinary code that knows nothing about Quint or Flutter. |
| `lib/stock_text.dart` | A widget that shows the inventory |
| `test/inventory_driver.dart` | The driver: calls the inventory and projects its state |
| `test/inventory_replay_test.dart` | The tests: replay the traces, and catch the bug |
| `test/broken_inventory.dart` | A `cancel` with a deliberate bug |
| `test/stock_text_test.dart` | An ordinary widget test |

The package `quint_connector` is a development dependency only, so it never becomes
part of your app.

## How the parts fit together

`inventory_replay_test.dart` starts the `quint-connector` program. The program reads the
traces and starts `inventory_driver.dart` as a second Dart program. It then sends the
steps to the driver and compares the state after each step. A breakpoint in the driver
or in the inventory therefore does not stop there when you debug the test.

The driver runs with `dart`, not inside the Flutter engine. This is why
`inventory.dart` imports no Flutter library. The widget imports the inventory, and never
the reverse.

## See it fail

In `lib/inventory.dart`, change `_openReservation` so that it refuses only shipped
reservations:

```dart
if (reservation.status == ReservationStatus.shipped) {
```

Run the tests again. `the inventory follows the specification` fails with the message
that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory.
2. In `pubspec.yaml`, change the source of the library. It is not on pub.dev yet:

   ```yaml
   quint_connector:
     git:
       url: https://github.com/j5ik2o/quint-connector
       path: adapters/flutter
   ```

3. Write your specification, and generate traces from it. The
   [guide](../inventory/README.md) shows how. Put the traces into `test/traces`.
4. In `inventory_replay_test.dart`, change `traces` to `['test/traces']`, and change the
   expected number of traces and steps.
5. Replace the inventory with your code. In the driver, change `main`, `step`, and
   `project`. The helper methods at the end convert between Quint values and Dart types.
6. Break your code on purpose, and check that the test fails. Keep that negative
   control, as `BrokenInventory` does here.

For a package without Flutter, remove the two `flutter` dependencies, `flutter_lints`,
and the widget with its test. Add the package `test`, import
`package:test/test.dart` in the replay test, and run `dart test`.

[The adapter README](../../adapters/flutter/README.md) describes the driver, the values,
and the options of a replay.
