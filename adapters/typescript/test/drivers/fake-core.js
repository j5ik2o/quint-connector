#!/usr/bin/env node
// Stands in for quint-connector. It prints its arguments to standard error and stops.
console.error(process.argv.slice(2).join("\n"));
process.exitCode = 1;
