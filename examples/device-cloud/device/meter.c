// SPDX-License-Identifier: Apache-2.0 OR MIT
#include "meter.h"

static void set_timer(meter *m, meter_timer timer, int64_t delay) {
  m->timer = timer;
  m->timer_at = m->now + delay;
}

static void stop_timer(meter *m) {
  m->timer = METER_TIMER_STOPPED;
  m->timer_at = 0;
}

static meter_request send_report(meter *m) {
  set_timer(m, METER_TIMER_ACK_DUE, METER_ACK_TIMEOUT_SECONDS);
  return METER_SEND_REPORT;
}

void meter_start(meter *m) {
  *m = (meter){.connected = true, .timer = METER_TIMER_STOPPED};
}

meter_request meter_measured(meter *m, int64_t units) {
  if (!m->connected || m->pending_units != 0 || m->sequence == METER_MAX_SEQUENCE || units < 1 ||
      units > METER_MAX_UNITS) {
    return METER_REFUSED;
  }
  m->sequence += 1;
  m->pending_units = (int32_t)units;
  return send_report(m);
}

void meter_acknowledged(meter *m, int64_t sequence) {
  if (m->pending_units != 0 && sequence == m->sequence) {
    m->pending_units = 0;
    stop_timer(m);
  }
}

meter_request meter_connected(meter *m) {
  m->connected = true;
  return m->pending_units != 0 ? send_report(m) : METER_NOTHING;
}

void meter_disconnected(meter *m) {
  m->connected = false;
  stop_timer(m);
}

meter_request meter_time(meter *m, int64_t now) {
  m->now = now;
  if (m->timer == METER_TIMER_STOPPED || now < m->timer_at) {
    return METER_NOTHING;
  }
  if (m->timer == METER_TIMER_RETRY_DUE) {
    return send_report(m);
  }
  set_timer(m, METER_TIMER_RETRY_DUE, METER_RETRY_DELAY_SECONDS);
  return METER_NOTHING;
}
