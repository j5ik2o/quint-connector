// SPDX-License-Identifier: Apache-2.0 OR MIT
// The logic of a water meter that reports usage to a server. It does no input
// or output and never reads a clock, so it runs on a device and in a simulator.
#ifndef METER_H
#define METER_H

#include <stdbool.h>
#include <stdint.h>

#define METER_MAX_UNITS 1000
#define METER_MAX_SEQUENCE INT64_C(9007199254740991)
#define METER_ACK_TIMEOUT_SECONDS 2
#define METER_RETRY_DELAY_SECONDS 1

typedef enum {
  METER_TIMER_STOPPED,
  METER_TIMER_ACK_DUE,  // stop waiting for the acknowledgement at timer_at
  METER_TIMER_RETRY_DUE // send the report again at timer_at
} meter_timer;

typedef struct {
  bool connected;
  int64_t sequence;      // number of the last report, 0 before the first one
  int32_t pending_units; // units of the unacknowledged report, or 0
  meter_timer timer;
  int64_t timer_at;
  int64_t now;
} meter;

// What the caller must do after an event.
typedef enum {
  METER_NOTHING,
  METER_SEND_REPORT, // send a report with `sequence` and `pending_units`
  METER_REFUSED      // the meter cannot accept the event, and nothing changed
} meter_request;

void meter_start(meter *m);

// Refused while a report is unacknowledged, while the meter is disconnected, for
// units outside 1 to METER_MAX_UNITS, and after report METER_MAX_SEQUENCE.
meter_request meter_measured(meter *m, int64_t units);
void meter_acknowledged(meter *m, int64_t sequence);
meter_request meter_connected(meter *m);
void meter_disconnected(meter *m);
// Call this at least once per second with the time in seconds.
meter_request meter_time(meter *m, int64_t now);

#endif
