package inventory

import (
	"os"
	"slices"
	"testing"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

const traces = "../inventory/traces"

// quint-connector starts this test binary again as the driver, and ServeDrivers then runs the driver.
func TestMain(m *testing.M) {
	quint.ServeDrivers(map[string]quint.DriverSpec{
		"inventory":     {Config: config, Init: newDriver((*Inventory).Cancel)},
		"broken cancel": {Config: config, Init: newDriver(brokenCancel)},
	})
	os.Exit(m.Run())
}

func TestInventoryFollowsTheSpecification(t *testing.T) {
	report := quint.ReplayFile{Driver: quint.TestBinary("inventory"), Traces: []string{traces}}.MustPass(t)

	// MustPass fails if a state differs. This makes sure that no trace is missing.
	want := []quint.ReplayedTrace{
		{TraceIndex: 0, StepsChecked: 20}, {TraceIndex: 1, StepsChecked: 20}, {TraceIndex: 2, StepsChecked: 20},
	}
	if !slices.Equal(report.Traces, want) {
		t.Errorf("got %v, want %v", report.Traces, want)
	}
}

func TestCancellationThatReturnsTheUnitsTwiceIsCaught(t *testing.T) {
	failure := quint.ReplayFile{Driver: quint.TestBinary("broken cancel"), Traces: []string{traces}}.MustFail(t)

	want := `trace 0 step 15 action Cancel: field available diverged: ` +
		`expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)`
	if failure.String() != want {
		t.Errorf("got  %s\nwant %s", failure, want)
	}
}
