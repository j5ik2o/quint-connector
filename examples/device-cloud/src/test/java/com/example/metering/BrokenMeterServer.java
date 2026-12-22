// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import java.time.InstantSource;

/**
 * A server with a deliberate bug, to show that the replay finds a real one.
 *
 * <p>It does not recognise a repeated report. When an acknowledgement is lost, the customer pays
 * twice.
 */
final class BrokenMeterServer extends MeterServer {
  BrokenMeterServer(InstantSource clock) {
    super(clock);
  }

  @Override
  boolean isApplied(long sequence) {
    return false;
  }
}
