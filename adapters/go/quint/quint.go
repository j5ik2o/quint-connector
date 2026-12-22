// SPDX-License-Identifier: Apache-2.0 OR MIT

// Package quint checks Go code against a Quint specification, from an ordinary test.
//
// A [Driver] connects the code to the actions and the state of the specification. The quint-connector program starts
// the driver as a process of its own, sends it the steps of each trace, and compares the states. This package answers
// the program, and starts it from a test:
//
//	func TestMain(m *testing.M) {
//		quint.ServeDrivers(map[string]quint.DriverSpec{
//			"counter": {Config: config, Init: newCounterDriver},
//		})
//		os.Exit(m.Run())
//	}
//
//	func TestCounter(t *testing.T) {
//		quint.ReplayFile{
//			Driver: quint.TestBinary("counter"),
//			Traces: []string{"testdata/traces"},
//		}.MustPass(t)
//	}
//
// The package is not part of the official Quint project.
package quint

// version is the version of this library, and of the only quint-connector program that it accepts.
const version = "0.1.0"
