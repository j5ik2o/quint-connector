// SPDX-License-Identifier: Apache-2.0 OR MIT
rootProject.name = "inventory-example"

// Here, Gradle builds quint-connector from this checkout. Remove the line from a copy, which then
// gets the published packages.
includeBuild("../../adapters/java")
