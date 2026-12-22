// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.util.List;
import java.util.stream.Collectors;

/** The syntax of {@code --driver-cmd} ({@code spec/sidecar-protocol.md} section 7). */
final class CommandLine {
  static final boolean IS_WINDOWS = System.getProperty("os.name").startsWith("Windows");

  private CommandLine() {}

  static String join(List<String> words) {
    return words.stream().map(CommandLine::quote).collect(Collectors.joining(" "));
  }

  /**
   * Everything between two quotes is literal, and parts that touch form one word. A single quote
   * therefore gets a part of its own, between double quotes.
   */
  private static String quote(String word) {
    return "'" + word.replace("'", "'\"'\"'") + "'";
  }

  /**
   * Prepares an argument for {@link ProcessBuilder}. On Windows, that class passes a double quote on
   * without an escape, and the started program then splits the argument at the wrong place.
   */
  static String forProcessBuilder(String argument, boolean windows) {
    return windows ? argument.replaceAll("(\\\\*)\"", "$1$1\\\\\"") : argument;
  }
}
