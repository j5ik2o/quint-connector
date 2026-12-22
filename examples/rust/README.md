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

`quint-connector-core` is a development dependency only, so it never
becomes part of your application.

## See it fail

In `src/lib.rs`, change `open_reservation` so that it refuses only shipped
reservations:

```rust
if reservation.status == ReservationStatus::Shipped {
```

Run the tests again. `the_inventory_follows_the_specification` fails at
trace 0, step 15, with the message that the guide explains.

## Use it for your own code

1. Add the development dependencies:

   ```toml
   [dev-dependencies]
   quint-connector-core = { git = "https://github.com/j5ik2o/quint-connector" }
   num-bigint = "0.5"
   ```

2. Copy `tests/inventory_mbt/` and replace the inventory with your type.
3. In `driver.rs`, change `config`, `init`, `step`, and `from_driver`. The
   helper functions at the end convert between Quint values and Rust
   types.
