// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"context"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
)

const (
	cliVariable = "QUINT_CONNECTOR_CLI"
	howToFix    = "Install it with\n" +
		"  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli\n" +
		"and put it on PATH, or set the environment variable " + cliVariable + " or the field Options.CLI to its path."
)

// program is the quint-connector program.
type program struct {
	path string
	// source is the place that named the path.
	source string
}

// findProgram stops at the first setting. A setting that names no program is an error, and the search does not go on.
func findProgram(setting string) (program, error) {
	source := "Options.CLI"
	if setting == "" {
		setting, source = os.Getenv(cliVariable), "the environment variable "+cliVariable
	}
	if setting == "" {
		path, err := exec.LookPath("quint-connector")
		if err != nil {
			return program{}, fmt.Errorf("cannot find quint-connector on PATH: %w. %s", err, howToFix)
		}
		return program{path, "PATH"}, nil
	}
	path, err := filepath.Abs(setting)
	if err == nil {
		path, err = exec.LookPath(path)
	}
	if err != nil {
		return program{}, fmt.Errorf("%s does not name a program: %w. %s", source, err, howToFix)
	}
	return program{path, source}, nil
}

var versionLine = regexp.MustCompile(`^quint-connector (\S+) \(Quint \S+\)\r?\n?$`)

// requireVersion rejects a program of another version (spec/sidecar-protocol.md §7.1). It asks before every replay,
// because the program can be replaced while the tests run.
func (p program) requireVersion(ctx context.Context) error {
	result, err := runProgram(ctx, p.path, "--version")
	if err != nil {
		return err
	}
	found := "does not report a version that this library knows"
	if line := versionLine.FindStringSubmatch(result.stdout); line != nil && result.exitCode == 0 {
		if line[1] == version {
			return nil
		}
		found = "has version " + line[1]
	}
	return fmt.Errorf("%s %s, but the Go library of quint-connector has version %s. Both must have the same version. "+
		"The program comes from %s. Install version %s of the program there, or use the version of the library that "+
		"is the version of the program", p.path, found, version, p.source, version)
}
