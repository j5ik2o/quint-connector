// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.util.List;
import java.util.stream.Collectors;

/** The syntax of {@code --driver-cmd} ({@code spec/sidecar-protocol.md} section 7). */
final class CommandLine {
  private CommandLine() {}

  static String join(List<String> words) {
    return words.stream().map(CommandLine::quote).collect(Collectors.joining(" "));
  }

  /**
   * Everything between two quotes is literal, and parts that touch form one word. A double quote
   * therefore gets a part of its own, between single quotes.
   */
  private static String quote(String word) {
    return '"' + word.replace("\"", "\"'\"'\"") + '"';
  }
}
