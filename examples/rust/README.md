# Inventory sample in Rust

The Rust implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

```
cargo test --package inventory-example
```

This does not need Quint.

| File | Content |
| ---- | ------- |
| `src/lib.rs` | The inventory. Ordinary code that knows nothing about Quint. |
| `src/broken.rs` | A `cancel` with a deliberate bug |
| `tests/inventory_mbt/driver.rs` | The driver: calls the inventory and projects its state |
| `tests/inventory_mbt/main.rs` | The tests: replay the traces, catch the bug, check the coverage of the traces |

[`quint-connector`](../../adapters/rust/README.md) is a development dependency
only, so it never becomes part of your application. It replays the traces in the
process of the test, so breakpoints in the driver and in the inventory work.

## See it fail

In `src/lib.rs`, change `open_reservation` so that it refuses only shipped
reservations:

```rust
if reservation.status == ReservationStatus::Shipped {
```

Run the tests again. `the_inventory_follows_the_specification` fails at
trace 0, step 15, with the message that the guide explains. The test for the
coverage of the traces fails with it, because it replays the same inventory.

## Use it for your own code

1. Add the development dependency:

   ```toml
   [dev-dependencies]
   quint-connector = { git = "https://github.com/j5ik2o/quint-connector" }
   ```

2. Copy `tests/inventory_mbt/`, your specification, and its traces. In
   `main.rs`, change `TRACES` and the expected number of traces and steps.
3. Replace the inventory with your type. In `driver.rs`, change `config`, `new`,
   `step`, and `project`.
4. Break your code on purpose, and check that the test fails. Keep that negative
   control, as `broken.rs` does here.
