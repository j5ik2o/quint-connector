// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** Stands in for Quint. It starts a trace, and never ends. */
final class HangingQuint {
  private HangingQuint() {}

  /** The process ID, and the directory of the traces. */
  record Started(long pid, Path traces) {}

  /** The arguments are the file with the version, the file for {@link Started}, and those of Quint. */
  public static void main(String[] arguments) throws Exception {
    List<String> quint = List.of(arguments).subList(2, arguments.length);
    if (quint.get(0).equals("--version")) {
      System.out.println(Files.readString(Path.of(arguments[0])).strip());
      return;
    }
    Path trace = Path.of(quint.get(quint.indexOf("--out-itf") + 1).replace("{seq}", "0"));
    // The file stays open, because Windows does not remove an open file.
    try (OutputStream open = Files.newOutputStream(trace)) {
      open.write('{');
      Path file = Path.of(arguments[1]);
      Path unfinished = file.resolveSibling("unfinished");
      Files.writeString(unfinished, ProcessHandle.current().pid() + "\n" + trace.getParent());
      Files.move(unfinished, file);
      Thread.sleep(Long.MAX_VALUE);
    }
  }

  /** The command of a run with this program. {@code directory} gets the files. */
  static List<String> run(Path directory) throws IOException {
    List<String> java = QuintReplay.javaCommand(System.getProperty("java.class.path"), HangingQuint.class);
    java.add(Path.of(System.getProperty("conformance"), "../../QUINT_VERSION").toString());
    java.add(started(directory).toString());
    StringBuilder script = new StringBuilder(CommandLine.IS_WINDOWS ? "@" : "#!/bin/sh\nexec ");
    java.forEach(word -> script.append('"').append(word).append("\" "));
    script.append(CommandLine.IS_WINDOWS ? "%*\r\n" : "\"$@\"\n");
    Path program = directory.resolve(CommandLine.IS_WINDOWS ? "quint.cmd" : "quint");
    Files.writeString(program, script);
    if (!program.toFile().setExecutable(true)) {
      throw new IOException("cannot make " + program + " executable");
    }
    return new ArrayList<>(
        List.of(
            System.getenv(Executable.VARIABLE),
            "run", "--quint", program.toString(), "--spec", "s.qnt", "--main", "m",
            "--driver-cmd", "none", "--json"));
  }

  static Started await(Path directory) throws Exception {
    Path file = started(directory);
    for (int i = 0; !Files.exists(file) && i < 300; i++) {
      Thread.sleep(100);
    }
    List<String> lines = Files.readAllLines(file);
    return new Started(Long.parseLong(lines.get(0)), Path.of(lines.get(1)));
  }

  private static Path started(Path directory) {
    return directory.resolve("started");
  }
}
