// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example;

import java.math.BigInteger;

final class Counter {
  private BigInteger count = BigInteger.ZERO;

  BigInteger count() {
    return count;
  }

  void increment(BigInteger amount) {
    count = count.add(amount);
  }

  void decrement(BigInteger amount) {
    count = count.subtract(amount);
  }
}
