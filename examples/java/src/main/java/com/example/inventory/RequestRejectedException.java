// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

/** The inventory refused a request. A refused request changes nothing. */
public class RequestRejectedException extends RuntimeException {
  private static final long serialVersionUID = 1L;

  /** Why the inventory refused the request. */
  public enum Reason {
    DUPLICATE_RESERVATION("the reservation identifier was already used"),
    INSUFFICIENT_STOCK("not enough stock is available"),
    UNKNOWN_RESERVATION("no reservation has this identifier"),
    RESERVATION_CLOSED("the reservation is already cancelled or shipped");

    private final String description;

    Reason(String description) {
      this.description = description;
    }
  }

  private final Reason reason;

  public RequestRejectedException(Reason reason) {
    super(reason.description);
    this.reason = reason;
  }

  public Reason reason() {
    return reason;
  }
}
