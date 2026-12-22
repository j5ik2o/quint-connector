// SPDX-License-Identifier: Apache-2.0 OR MIT
// Runs the meter as a program that reads and writes one JSON object per line.
//
// Input, one event per line:
//   {"type":"ack","sequence":1}    a message from the server
//   {"type":"measure","units":3}   the meter measured usage
//   {"type":"link","up":false}     the connection was lost or is back
//   {"type":"time","now":5}        the time in seconds
//
// Output, after the start and after each event: the messages to the server, then
// one line with the state of the meter. The state line ends the output, so a
// caller never needs a timeout to know that the meter is done.
#include "json_line.h"
#include "meter.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

static bool is_event(const json_line *line, const char *type, const char *name, bool boolean) {
  return strcmp(line->type, type) == 0 && strcmp(line->name, name) == 0 &&
         line->is_boolean == boolean;
}

static meter_request handle(meter *m, const char *text) {
  json_line line;
  if (!json_line_parse(text, &line)) {
    return METER_REFUSED;
  }
  if (is_event(&line, "ack", "sequence", false)) {
    meter_acknowledged(m, line.value);
    return METER_NOTHING;
  }
  if (is_event(&line, "measure", "units", false)) {
    return meter_measured(m, line.value);
  }
  if (is_event(&line, "time", "now", false)) {
    return meter_time(m, line.value);
  }
  if (is_event(&line, "link", "up", true)) {
    if (line.value != 0) {
      return meter_connected(m);
    }
    meter_disconnected(m);
    return METER_NOTHING;
  }
  return METER_REFUSED;
}

static const char *timer_name(meter_timer timer) {
  switch (timer) {
  case METER_TIMER_ACK_DUE:
    return "ackDue";
  case METER_TIMER_RETRY_DUE:
    return "retryDue";
  case METER_TIMER_STOPPED:
    break;
  }
  return "stopped";
}

static void write_report(const meter *m) {
  printf("{\"type\":\"report\",\"sequence\":%" PRId64 ",\"units\":%" PRId32 "}\n", m->sequence,
         m->pending_units);
}

static void write_state(const meter *m) {
  printf("{\"type\":\"state\",\"connected\":%s,\"sequence\":%" PRId64 ",\"pendingUnits\":%" PRId32
         ",\"timer\":\"%s\",\"timerAt\":%" PRId64 "}\n",
         m->connected ? "true" : "false", m->sequence, m->pending_units, timer_name(m->timer),
         m->timer_at);
  // Standard output is a pipe, so C would hold the lines back without this.
  fflush(stdout);
}

int main(void) {
  meter m;
  meter_start(&m);
  write_state(&m);

  char text[256];
  while (fgets(text, sizeof text, stdin) != NULL) {
    meter_request request = strchr(text, '\n') == NULL ? METER_REFUSED : handle(&m, text);
    if (request == METER_REFUSED) {
      fprintf(stderr, "meter_simulator: cannot accept %s\n", text);
      return 1;
    }
    if (request == METER_SEND_REPORT) {
      write_report(&m);
    }
    write_state(&m);
  }
  return ferror(stdin) || ferror(stdout) ? 1 : 0;
}
