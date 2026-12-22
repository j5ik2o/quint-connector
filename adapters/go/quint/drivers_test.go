// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint_test

import (
	"fmt"
	"math/big"
	"os"
	"testing"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

func TestMain(m *testing.M) {
	runFakeProgram()
	runHangingQuint()
	drivers := map[string]quint.DriverSpec{
		"counter":        {Config: counterConfig, Init: newCounter(0)},
		"counter-broken": {Config: counterConfig, Init: newCounter(1)},
		"values":         {Config: valuesConfig, Init: newValues(false)},
		"values-broken":  {Config: valuesConfig, Init: newValues(true)},
	}
	for name, behaviour := range behaviours {
		drivers[name] = quint.DriverSpec{Config: specialConfig, Init: newSpecial(behaviour)}
	}
	quint.ServeDrivers(drivers)
	os.Exit(m.Run())
}

// The implementation of the suite "counter" (spec/conformance/README.md).

var counterConfig = quint.Config{CompareFields: []string{"count"}, KnownActions: []string{"Increment", "Decrement"}}

type counter struct {
	count big.Int
	// The broken counter adds one too many.
	surplus int64
}

func newCounter(surplus int64) quint.InitFunc {
	return func(quint.Picks) (quint.Driver, error) { return &counter{surplus: surplus}, nil }
}

func (c *counter) Step(action string, picks quint.Picks) error {
	amount := picks.Get("amount").(quint.Integer).BigInt()
	switch action {
	case "Increment":
		c.count.Add(&c.count, amount.Add(amount, big.NewInt(c.surplus)))
	case "Decrement":
		c.count.Sub(&c.count, amount)
	default:
		return fmt.Errorf("no handler for the action %s", action)
	}
	return nil
}

func (c *counter) Project() (quint.Record, error) {
	return quint.Record{"count": quint.BigInt(&c.count)}, nil
}

// The implementation of the suite "values". It keeps ordinary Go values.

var valuesConfig = quint.Config{
	CompareFields: []string{"number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"},
	KnownActions: []string{
		"SetNumber", "SetFlag", "SetText", "SwapPair", "AddMembers", "MergeLabels", "InvertProfile", "RotateShape",
		"AppendRows",
	},
}

type shape struct {
	kind                  string
	radius, width, height *big.Int
}

type values struct {
	number     *big.Int
	flag       bool
	text       string
	pairName   string
	pairNumber *big.Int
	// A big.Int is not comparable, so the keys are decimal.
	members       map[string]*big.Int
	labels        map[string]string
	profileName   string
	profileActive bool
	shape         shape
	rows          [][]*big.Int
}

func newValues(broken bool) quint.InitFunc {
	return func(picks quint.Picks) (quint.Driver, error) {
		number := new(big.Int)
		if !broken {
			number = picks.Get("firstNumber").(quint.Integer).BigInt()
		}
		return &values{
			number: number, pairNumber: new(big.Int), members: map[string]*big.Int{}, labels: map[string]string{},
			shape: shape{kind: "Empty"},
		}, nil
	}
}

func (v *values) Step(action string, picks quint.Picks) error {
	switch action {
	case "SetNumber":
		v.number = picks.Get("newNumber").(quint.Integer).BigInt()
	case "SetFlag":
		v.flag = bool(picks.Get("newFlag").(quint.Bool))
	case "SetText":
		v.text = string(picks.Get("newText").(quint.String))
	case "SwapPair":
		pair := picks.Get("newPair").(quint.Tuple)
		v.pairName, v.pairNumber = string(pair[1].(quint.String)), pair[0].(quint.Integer).BigInt()
	case "AddMembers":
		for _, member := range picks.Get("newMembers").(quint.Set) {
			number := member.(quint.Integer).BigInt()
			v.members[number.String()] = number
		}
	case "MergeLabels":
		for _, label := range picks.Get("newLabels").(quint.Map) {
			v.labels[label.Key.(quint.Integer).String()] = string(label.Value.(quint.String))
		}
	case "InvertProfile":
		profile := picks.Get("newProfile").(quint.Record)
		v.profileName, v.profileActive = string(profile["name"].(quint.String)), !bool(profile["active"].(quint.Bool))
	case "RotateShape":
		variant := picks.Get("newShape").(quint.Variant)
		v.shape = shape{kind: variant.Tag}
		switch variant.Tag {
		case "Circle":
			v.shape.radius = variant.Value.(quint.Integer).BigInt()
		case "Rect":
			size := variant.Value.(quint.Record)
			v.shape.width, v.shape.height = size["height"].(quint.Integer).BigInt(), size["width"].(quint.Integer).BigInt()
		}
	case "AppendRows":
		for _, row := range picks.Get("newRows").(quint.List) {
			var numbers []*big.Int
			for _, number := range row.(quint.List) {
				numbers = append(numbers, number.(quint.Integer).BigInt())
			}
			v.rows = append(v.rows, numbers)
		}
	default:
		return fmt.Errorf("no handler for the action %s", action)
	}
	return nil
}

func (v *values) Project() (quint.Record, error) {
	members, labels, rows := quint.Set{}, quint.Map{}, quint.List{}
	for _, member := range v.members {
		members = append(members, quint.BigInt(member))
	}
	for digits, label := range v.labels {
		key, ok := new(big.Int).SetString(digits, 10)
		if !ok {
			return nil, fmt.Errorf("%s is not a number", digits)
		}
		labels = append(labels, quint.Entry{Key: quint.BigInt(key), Value: quint.String(label)})
	}
	for _, numbers := range v.rows {
		row := quint.List{}
		for _, number := range numbers {
			row = append(row, quint.BigInt(number))
		}
		rows = append(rows, row)
	}
	projected := quint.Variant{Tag: v.shape.kind}
	switch v.shape.kind {
	case "Circle":
		projected.Value = quint.BigInt(v.shape.radius)
	case "Rect":
		projected.Value = quint.Record{"width": quint.BigInt(v.shape.width), "height": quint.BigInt(v.shape.height)}
	}
	return quint.Record{
		"number":  quint.BigInt(v.number),
		"flag":    quint.Bool(v.flag),
		"text":    quint.String(v.text),
		"pair":    quint.Tuple{quint.String(v.pairName), quint.BigInt(v.pairNumber)},
		"members": members,
		"labels":  labels,
		"profile": quint.Record{"name": quint.String(v.profileName), "active": quint.Bool(v.profileActive)},
		"shape":   projected,
		"rows":    rows,
	}, nil
}
