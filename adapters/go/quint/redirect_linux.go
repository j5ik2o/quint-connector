// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"os"
	"syscall"
)

// redirect uses dup3, because Linux has no dup2 on some processors, for example on arm64.
func redirect(from, to int) error {
	return os.NewSyscallError("dup3", syscall.Dup3(from, to, 0))
}
