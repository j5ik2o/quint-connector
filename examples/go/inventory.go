// Package inventory reserves stock for customers.
//
// This is ordinary domain code. It does not know that a Quint specification exists. driver_test.go connects the two.
package inventory

import (
	"errors"
	"fmt"
	"maps"
)

// The reasons for a rejected request. A rejected request changes nothing.
var (
	ErrDuplicateReservation = errors.New("duplicate reservation")
	ErrInsufficientStock    = errors.New("insufficient stock")
	ErrUnknownReservation   = errors.New("unknown reservation")
	ErrReservationClosed    = errors.New("reservation closed")
)

// Status says what happened to a reservation. Only an open one can still change.
type Status int

// The states of a reservation.
const (
	Open Status = iota
	Cancelled
	Shipped
)

// Reservation is a number of units of one product, set aside for a customer.
type Reservation struct {
	Product  string
	Quantity int
	Status   Status
}

// Inventory is the stock of a warehouse, and its reservations.
type Inventory struct {
	onHand       map[string]int
	available    map[string]int
	reservations map[string]Reservation
}

// New returns an empty inventory.
func New() *Inventory {
	return &Inventory{
		onHand:       map[string]int{},
		available:    map[string]int{},
		reservations: map[string]Reservation{},
	}
}

// Receive adds units that arrived at the warehouse.
func (i *Inventory) Receive(product string, quantity int) error {
	if err := requirePositive(quantity); err != nil {
		return err
	}
	i.onHand[product] += quantity
	i.available[product] += quantity
	return nil
}

// Reserve sets units aside under an identifier that the caller chooses.
func (i *Inventory) Reserve(id, product string, quantity int) error {
	if err := requirePositive(quantity); err != nil {
		return err
	}
	if _, exists := i.reservations[id]; exists {
		return ErrDuplicateReservation
	}
	if quantity > i.available[product] {
		return ErrInsufficientStock
	}
	i.available[product] -= quantity
	i.reservations[id] = Reservation{Product: product, Quantity: quantity, Status: Open}
	return nil
}

// Cancel gives the units of an open reservation back.
func (i *Inventory) Cancel(id string) error {
	reservation, exists := i.reservations[id]
	if !exists {
		return ErrUnknownReservation
	}
	if reservation.Status != Open {
		return ErrReservationClosed
	}
	i.available[reservation.Product] += reservation.Quantity
	i.close(id, Cancelled)
	return nil
}

// Ship sends the units of an open reservation to the customer.
func (i *Inventory) Ship(id string) error {
	reservation, exists := i.reservations[id]
	if !exists {
		return ErrUnknownReservation
	}
	if reservation.Status != Open {
		return ErrReservationClosed
	}
	i.onHand[reservation.Product] -= reservation.Quantity
	i.close(id, Shipped)
	return nil
}

// OnHand returns the units in the warehouse, reserved or not.
func (i *Inventory) OnHand(product string) int { return i.onHand[product] }

// Available returns the units that a new reservation can take.
func (i *Inventory) Available(product string) int { return i.available[product] }

// Reservations returns every reservation ever accepted, by identifier.
func (i *Inventory) Reservations() map[string]Reservation { return maps.Clone(i.reservations) }

func (i *Inventory) close(id string, status Status) {
	reservation := i.reservations[id]
	reservation.Status = status
	i.reservations[id] = reservation
}

func requirePositive(quantity int) error {
	if quantity <= 0 {
		return fmt.Errorf("the quantity must be positive, got %d", quantity)
	}
	return nil
}
