// SPDX-License-Identifier: Apache-2.0 OR MIT

//go:build unix && !linux

package quint

import (
	"os"
	"syscall"
)

func redirect(from, to int) error {
	return os.NewSyscallError("dup2", syscall.Dup2(from, to))
}
