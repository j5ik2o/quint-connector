// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import com.networknt.schema.Error;
import com.networknt.schema.InputFormat;
import com.networknt.schema.Schema;
import com.networknt.schema.SchemaRegistry;
import com.networknt.schema.SpecificationVersion;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/** Checks messages against {@code messages.schema.json}. */
final class MessageSchema {
  private final Schema schema;

  private MessageSchema(Schema schema) {
    this.schema = schema;
  }

  static MessageSchema load() throws IOException {
    String text = Files.readString(Path.of("messages.schema.json"));
    return new MessageSchema(
        SchemaRegistry.withDefaultDialect(SpecificationVersion.DRAFT_2020_12)
            .getSchema(text, InputFormat.JSON));
  }

  /** Returns the message, or throws if it breaks the schema. */
  String check(String message) {
    List<Error> errors = schema.validate(message, InputFormat.JSON);
    if (!errors.isEmpty()) {
      throw new IllegalArgumentException("message " + message + " breaks the schema: " + errors);
    }
    return message;
  }
}
