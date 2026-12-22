// SPDX-License-Identifier: Apache-2.0 OR MIT

// Command standalone is a driver that is a program of its own.
package main

import (
	"fmt"
	"math/big"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

type counterDriver struct {
	count big.Int
}

func (d *counterDriver) Step(action string, picks quint.Picks) error {
	fmt.Println("noise from the implementation")
	amount := picks.Get("amount").(quint.Integer).BigInt()
	if action == "Decrement" {
		amount.Neg(amount)
	}
	d.count.Add(&d.count, amount)
	return nil
}

func (d *counterDriver) Project() (quint.Record, error) {
	return quint.Record{"count": quint.BigInt(&d.count)}, nil
}

func main() {
	config := quint.Config{CompareFields: []string{"count"}, KnownActions: []string{"Increment", "Decrement"}}
	quint.RunDriver(config, func(quint.Picks) (quint.Driver, error) { return &counterDriver{}, nil })
}
