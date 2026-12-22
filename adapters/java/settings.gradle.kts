// SPDX-License-Identifier: Apache-2.0 OR MIT
rootProject.name = "quint-connector"

include("cli", "junit")
project(":cli").name = "quint-connector-cli"
project(":junit").name = "quint-connector-junit"
