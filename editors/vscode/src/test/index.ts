import { writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  oneClientForBothLanguages, trustedExecutableOnly, changedProviderInvalidatesCompletion,
} from "./pair.test";

export async function run() {
  await oneClientForBothLanguages();
  await trustedExecutableOnly();
  await changedProviderInvalidatesCompletion();
  writeFileSync(join(process.env.RATTLE_TEST_TOOLS!, "passed"), process.env.RATTLE_TEST_ORDER!);
}
