package inventory

import (
	"errors"
	"fmt"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

var config = quint.Config{
	CompareFields: []string{"onHand", "available", "reservations", "lastOutcome"},
	KnownActions:  []string{"Receive", "Reserve", "Cancel", "Ship"},
}

// The products of the specification (PRODUCTS in inventory.qnt).
var products = []string{"keyboard", "mouse"}

var statuses = map[Status]string{Open: "Open", Cancelled: "Cancelled", Shipped: "Shipped"}

var outcomes = map[error]string{
	nil:                     "Accepted",
	ErrDuplicateReservation: "DuplicateReservation",
	ErrInsufficientStock:    "InsufficientStock",
	ErrUnknownReservation:   "UnknownReservation",
	ErrReservationClosed:    "ReservationClosed",
}

// driver translates between the Quint specification and the inventory.
//
// It decides nothing about inventories. It calls the implementation, remembers what the implementation answered, and
// shows the result in the shape of the specification state.
type driver struct {
	inventory *Inventory
	// cancel exists only for the deliberate bug in broken_test.go.
	cancel func(inventory *Inventory, id string) error
	// lastOutcome is a variant of Outcome in the specification.
	lastOutcome string
}

// newDriver returns the function that creates a new driver, with a new inventory, for every trace.
func newDriver(cancel func(*Inventory, string) error) quint.InitFunc {
	return func(quint.Picks) (quint.Driver, error) {
		return &driver{inventory: New(), cancel: cancel, lastOutcome: "NoRequest"}, nil
	}
}

func (d *driver) Step(action string, picks quint.Picks) error {
	answer := d.request(action, picks)
	outcome, known := outcomes[answer]
	if !known {
		return answer
	}
	// A rejection is an answer to compare, not a driver error.
	d.lastOutcome = outcome
	return nil
}

func (d *driver) request(action string, picks quint.Picks) error {
	// Quint integers have no size limit. Int panics if the value does not fit, and the panic fails the replay.
	quantity := func() int { return picks.Get("quantity").(quint.Integer).Int() }
	text := func(name string) string { return string(picks.Get(name).(quint.String)) }
	switch action {
	case "Receive":
		return d.inventory.Receive(text("product"), quantity())
	case "Reserve":
		return d.inventory.Reserve(text("id"), text("product"), quantity())
	case "Cancel":
		return d.cancel(d.inventory, text("id"))
	case "Ship":
		return d.inventory.Ship(text("id"))
	default:
		return fmt.Errorf("no handler for the action %s", action)
	}
}

func (d *driver) Project() (quint.Record, error) {
	var onHand, available, reservations quint.Map
	for _, product := range products {
		name := quint.String(product)
		onHand = append(onHand, quint.Entry{Key: name, Value: quint.Int(d.inventory.OnHand(product))})
		available = append(available, quint.Entry{Key: name, Value: quint.Int(d.inventory.Available(product))})
	}
	for id, reservation := range d.inventory.Reservations() {
		status, known := statuses[reservation.Status]
		if !known {
			return nil, errors.New("a reservation has an unknown status")
		}
		reservations = append(reservations, quint.Entry{Key: quint.String(id), Value: quint.Record{
			"product":  quint.String(reservation.Product),
			"quantity": quint.Int(reservation.Quantity),
			"status":   quint.Variant{Tag: status},
		}})
	}
	return quint.Record{
		"onHand":       onHand,
		"available":    available,
		"reservations": reservations,
		"lastOutcome":  quint.Variant{Tag: d.lastOutcome},
	}, nil
}
