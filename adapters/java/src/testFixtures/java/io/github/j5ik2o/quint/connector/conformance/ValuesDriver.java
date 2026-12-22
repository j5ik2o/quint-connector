// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.conformance;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;

/** The driver of the {@code values} suite in {@code spec/conformance/README.md}. */
public final class ValuesDriver implements Driver {
  private record Pair(String text, BigInteger number) {}

  private record Profile(String name, boolean active) {}

  private sealed interface Shape {
    record Empty() implements Shape {}

    record Circle(BigInteger radius) implements Shape {}

    record Rect(BigInteger width, BigInteger height) implements Shape {}
  }

  /** The implementation under test. */
  private static final class Store {
    private BigInteger number;
    private boolean flag;
    private String text = "";
    private Pair pair = new Pair("", BigInteger.ZERO);
    private final Set<BigInteger> members = new HashSet<>();
    private final Map<BigInteger, String> labels = new HashMap<>();
    private Profile profile = new Profile("", false);
    private Shape shape = new Shape.Empty();
    private final List<List<BigInteger>> rows = new ArrayList<>();

    private Store(BigInteger number) {
      this.number = number;
    }

    void invertProfile(Profile source) {
      profile = new Profile(source.name(), !source.active());
    }

    void rotateShape(Shape source) {
      shape = source instanceof Shape.Rect rect ? new Shape.Rect(rect.height(), rect.width()) : source;
    }
  }

  private static final DriverConfig CONFIG =
      new DriverConfig(
          List.of("number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"),
          List.of(
              "SetNumber",
              "SetFlag",
              "SetText",
              "SwapPair",
              "AddMembers",
              "MergeLabels",
              "InvertProfile",
              "RotateShape",
              "AppendRows"));

  private final Store store;

  private ValuesDriver(Store store) {
    this.store = store;
  }

  /** Runs the correct implementation, or the broken one with {@code --broken}. */
  public static void main(String[] args) {
    boolean broken = List.of(args).contains("--broken");
    DriverProcess.run(
        CONFIG,
        picks ->
            new ValuesDriver(
                new Store(broken ? BigInteger.ZERO : picks.get("firstNumber").asInteger())));
  }

  @Override
  public void step(String action, Picks picks) {
    switch (action) {
      case "SetNumber" -> store.number = picks.get("newNumber").asInteger();
      case "SetFlag" -> store.flag = picks.get("newFlag").asBoolean();
      case "SetText" -> store.text = picks.get("newText").asString();
      case "SwapPair" -> {
        List<Value> pair = picks.get("newPair").asTuple();
        store.pair = new Pair(pair.get(1).asString(), pair.get(0).asInteger());
      }
      case "AddMembers" ->
          picks.get("newMembers").asSet().forEach(member -> store.members.add(member.asInteger()));
      case "MergeLabels" ->
          picks
              .get("newLabels")
              .asMap()
              .forEach((key, label) -> store.labels.put(key.asInteger(), label.asString()));
      case "InvertProfile" -> {
        Value profile = picks.get("newProfile");
        store.invertProfile(
            new Profile(profile.field("name").asString(), profile.field("active").asBoolean()));
      }
      case "RotateShape" -> store.rotateShape(shape(picks.get("newShape").asVariant()));
      case "AppendRows" ->
          picks
              .get("newRows")
              .asList()
              .forEach(row -> store.rows.add(row.asList().stream().map(Value::asInteger).toList()));
      default -> throw new IllegalArgumentException("unknown action " + action);
    }
  }

  private static Shape shape(Value.VariantValue variant) {
    Value payload = variant.value();
    return switch (variant.tag()) {
      case "Empty" -> new Shape.Empty();
      case "Circle" -> new Shape.Circle(payload.asInteger());
      case "Rect" ->
          new Shape.Rect(payload.field("width").asInteger(), payload.field("height").asInteger());
      default -> throw new IllegalArgumentException("unknown shape " + variant.tag());
    };
  }

  @Override
  public Map<String, Value> project() {
    return Map.of(
        "number", Value.of(store.number),
        "flag", Value.of(store.flag),
        "text", Value.of(store.text),
        "pair", Value.tuple(Value.of(store.pair.text()), Value.of(store.pair.number())),
        "members", Value.set(store.members.stream().map(Value::of).collect(Collectors.toSet())),
        "labels",
            Value.map(
                store.labels.entrySet().stream()
                    .collect(
                        Collectors.toMap(
                            label -> Value.of(label.getKey()), label -> Value.of(label.getValue())))),
        "profile",
            Value.record(
                Map.of(
                    "name", Value.of(store.profile.name()),
                    "active", Value.of(store.profile.active()))),
        "shape", project(store.shape),
        "rows", Value.list(store.rows.stream().map(ValuesDriver::project).toList()));
  }

  private static Value project(List<BigInteger> row) {
    return Value.list(row.stream().map(Value::of).toList());
  }

  private static Value project(Shape shape) {
    if (shape instanceof Shape.Circle circle) {
      return Value.variant("Circle", Value.of(circle.radius()));
    }
    if (shape instanceof Shape.Rect rect) {
      return Value.variant(
          "Rect",
          Value.record(
              Map.of("width", Value.of(rect.width()), "height", Value.of(rect.height()))));
    }
    return Value.variant("Empty");
  }
}
