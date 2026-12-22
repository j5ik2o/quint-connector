// SPDX-License-Identifier: Apache-2.0 OR MIT

/// A value or a message is not what the code that reads it needs.
class InvalidValueException implements Exception {
  /// Creates the exception.
  InvalidValueException(this.message);

  /// What is wrong.
  final String message;

  @override
  String toString() => message;
}
