import { join } from "node:path";

export const CONFORMANCE = join(import.meta.dirname, "../../../spec/conformance");

export function driverFile(name: string): string {
  return join(import.meta.dirname, "drivers", name);
}
