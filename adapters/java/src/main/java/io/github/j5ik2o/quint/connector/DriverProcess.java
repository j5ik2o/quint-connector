// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import io.github.j5ik2o.quint.connector.internal.Json;
import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;

/** The process that the core starts with {@code --driver-cmd}. */
public final class DriverProcess {
  private DriverProcess() {}

  /**
   * Answers the requests of the core until it sends {@code shutdown}, and then ends the JVM. This
   * method does not return.
   *
   * <p>Call it as the first statement of {@code main}. From then on, {@link System#out} writes to
   * standard error, and {@link System#in} is empty. Output that bypasses {@code System.out} still
   * reaches the core and fails the run. Examples are native code and a child process that inherits
   * the standard output.
   */
  public static void run(DriverConfig config, DriverFactory factory) {
    int exitCode = 1;
    try {
      InputStream requests = System.in;
      OutputStream replies = new FileOutputStream(FileDescriptor.out);
      System.setOut(System.err);
      System.setIn(InputStream.nullInputStream());
      exitCode = serve(new Session(config, factory), requests, replies, System.err);
    } catch (Throwable failure) {
      failure.printStackTrace();
    } finally {
      // A thread that the implementation left running must not keep the process alive.
      System.exit(exitCode);
    }
  }

  static int serve(Session session, InputStream in, OutputStream out, PrintStream log)
      throws IOException {
    try {
      return answerRequests(session, new BufferedInputStream(in), out, log);
    } finally {
      release(session, log);
    }
  }

  private static int answerRequests(
      Session session, InputStream requests, OutputStream replies, PrintStream log)
      throws IOException {
    while (true) {
      byte[] line = readLine(requests);
      if (line == null) {
        log.println("quint-connector: the requests ended without shutdown");
        return 1;
      }
      boolean last = false;
      boolean failed = false;
      byte[] reply;
      try {
        Request request = Request.parse(line);
        last = request instanceof Request.Shutdown;
        reply = encode(session.handle(request));
      } catch (Throwable failure) {
        failure.printStackTrace(log);
        failed = true;
        reply = errorReply(failure);
      }
      replies.write(reply);
      replies.flush();
      if (failed) {
        // The release can block, so it comes after the reply that names the first failure.
        release(session, log);
      }
      if (last) {
        return failed ? 1 : 0;
      }
    }
  }

  /** Returns the next line without its end, or null if the input ends before a complete line. */
  private static byte[] readLine(InputStream in) throws IOException {
    ByteArrayOutputStream line = new ByteArrayOutputStream();
    for (int b = in.read(); b != '\n'; b = in.read()) {
      if (b < 0) {
        return null;
      }
      line.write(b);
    }
    // A carriage return before the line feed is JSON whitespace, so the parser accepts it.
    return line.toByteArray();
  }

  private static void release(Session session, PrintStream log) {
    try {
      session.close();
    } catch (Throwable failure) {
      failure.printStackTrace(log);
    }
  }

  private static byte[] encode(Json.Obj reply) {
    try {
      // The encoder of a charset reports a lone surrogate. String.getBytes replaces it.
      ByteBuffer bytes =
          StandardCharsets.UTF_8.newEncoder().encode(CharBuffer.wrap(reply.write() + "\n"));
      byte[] line = new byte[bytes.remaining()];
      bytes.get(line);
      return line;
    } catch (CharacterCodingException e) {
      throw new InvalidValueException("a string in the reply has half of a surrogate pair");
    }
  }

  private static byte[] errorReply(Throwable failure) {
    String message = failure.getMessage();
    String reason = message == null || message.isBlank() ? failure.getClass().getName() : message;
    Json.Obj reply = Json.object("ok", new Json.Bool(false), "error", new Json.Str(reason));
    return (reply.write() + "\n").getBytes(StandardCharsets.UTF_8);
  }
}
