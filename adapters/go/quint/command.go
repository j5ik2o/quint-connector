// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"errors"
	"fmt"
	"os"
	"strings"
	"sync"
)

// Command starts a driver: the program, and then its arguments. Each element arrives as it is, also one with spaces.
type Command []string

// driverArgument tells a test binary to be a driver.
const driverArgument = "quint-connector-driver"

// served has the names that ServeDrivers got.
var served sync.Map

// DriverSpec is a driver that a test binary can serve.
type DriverSpec struct {
	Config Config
	Init   InitFunc
}

// ServeDrivers makes the test binary able to run as a driver. Call it once, in TestMain, before m.Run. The keys are
// names of your choice.
//
// [TestBinary] starts the test binary again, as the driver with a name. In that process, ServeDrivers runs the driver
// like [RunDriver], and does not return. In every other process it only remembers the names.
func ServeDrivers(drivers map[string]DriverSpec) {
	if len(os.Args) == 3 && os.Args[1] == driverArgument {
		driver, exists := drivers[os.Args[2]]
		if !exists {
			// Without the exit, the process would run the tests, and they would start the next process.
			fmt.Fprintf(os.Stderr, "quint-connector: ServeDrivers got no driver %q\n", os.Args[2])
			os.Exit(1)
		}
		RunDriver(driver.Config, driver.Init)
	}
	for name := range drivers {
		served.Store(name, true)
	}
}

// TestBinary is the command for a driver that [ServeDrivers] serves in this test binary.
func TestBinary(name string) Command {
	program, err := os.Executable()
	if err != nil {
		panic(fmt.Sprintf("quint: cannot find the test binary: %v", err))
	}
	return Command{program, driverArgument, name}
}

// check rejects a driver that ServeDrivers does not know. Without the call of ServeDrivers, the test binary would run
// its tests in place of the driver, and each of them would start the test binary again.
func (c Command) check() error {
	if len(c) == 0 || c[0] == "" {
		return errors.New("the replay has no driver. Set the field Driver, for example to quint.TestBinary(name)")
	}
	if len(c) == 3 && c[1] == driverArgument {
		if _, ok := served.Load(c[2]); !ok {
			return fmt.Errorf("the test binary does not serve the driver %q. Give it to quint.ServeDrivers in TestMain, "+
				"before m.Run", c[2])
		}
	}
	return nil
}

// String returns the command in the syntax of --driver-cmd (spec/sidecar-protocol.md §7).
func (c Command) String() string {
	arguments := make([]string, len(c))
	for i, argument := range c {
		// There is no escape character. Quoted parts that touch form one argument, so "..." holds everything except a
		// double quote, and '"' holds that.
		arguments[i] = `"` + strings.ReplaceAll(argument, `"`, `"'"'"`) + `"`
	}
	return strings.Join(arguments, " ")
}
