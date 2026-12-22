// SPDX-License-Identifier: Apache-2.0 OR MIT

//go:build quint

package quint_test

import (
	"testing"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

// This needs Quint, so it runs only with -tags quint.
func TestNewTraces(t *testing.T) {
	run := quint.Run{
		Driver: quint.TestBinary("counter"), Spec: "../../../spec/counter.qnt", Main: "counter",
		MaxSamples: 5, MaxSteps: 10, TraceCount: 5, Options: quint.Options{Seed: "0x51ab"},
	}
	report := run.MustPass(t)
	if len(report.Traces) != 5 || report.Seed != "0x51ab" {
		t.Errorf("got %+v", report)
	}
	run.Driver = quint.TestBinary("counter-broken")
	if got := run.MustFail(t); got.Kind != quint.Divergence || got.Action != "Increment" {
		t.Errorf("got %v", got)
	}
}
