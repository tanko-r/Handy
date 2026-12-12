// The Rust app compiles in a copy of @handy-computer/models' catalog.json
// (src-tauri can't depend on node_modules: cargo-only builds never run bun
// install). This keeps the copy identical to the version pinned in
// package.json.
//
//   bun run sync:catalog    copy the package's catalog.json into src-tauri
//   bun run check:catalog   fail if the copy differs (CI)
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";

const require = createRequire(import.meta.url);
const source = require.resolve("@handy-computer/models/catalog.json");
const target = fileURLToPath(
  new URL("../src-tauri/src/catalog/catalog.json", import.meta.url),
);
// The package's exports don't expose package.json; it sits beside the catalog.
const { version } = JSON.parse(
  readFileSync(join(dirname(source), "package.json"), "utf8"),
) as { version: string };

// The custom portable build adds Nano without replacing unrelated model entries.
// Keep the addition explicit and reproducible when syncing the upstream catalog.
const expectedCatalog = JSON.parse(readFileSync(source, "utf8"));
const local = JSON.parse(
  readFileSync(
    new URL("../src-tauri/src/catalog/catalog.local.json", import.meta.url),
    "utf8",
  ),
);
for (const { before, model } of local.models) {
  if (expectedCatalog.models.some((m: { id: string }) => m.id === model.id)) {
    throw new Error(`Local model ${model.id} already exists upstream`);
  }
  const index = expectedCatalog.models.findIndex(
    (m: { id: string }) => m.id === before,
  );
  if (index < 0) throw new Error(`Missing catalog insertion point ${before}`);
  expectedCatalog.models.splice(index, 0, model);
}
Object.assign(expectedCatalog.results, local.results);
expectedCatalog.transcribeCpp = local.transcribeCpp;
const expected = Buffer.from(JSON.stringify(expectedCatalog, null, 2) + "\n");
// Only a missing copy counts as "differs"; any other read error is rethrown
// rather than overwriting a file that couldn't be read.
let current: Buffer | undefined;
try {
  current = readFileSync(target);
} catch (e) {
  if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e;
}

if (
  current &&
  isDeepStrictEqual(JSON.parse(current.toString()), expectedCatalog)
) {
  console.log(
    `catalog.json matches @handy-computer/models@${version} + local extension`,
  );
} else if (process.argv.includes("--check")) {
  console.error(
    `src-tauri/src/catalog/catalog.json differs from @handy-computer/models@${version}; run \`bun run sync:catalog\``,
  );
  process.exit(1);
} else {
  writeFileSync(target, expected);
  console.log(`catalog.json synced from @handy-computer/models@${version}`);
}
