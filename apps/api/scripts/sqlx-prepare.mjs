// Regenerates apps/api/.sqlx (sqlx's offline query data) without sqlx-cli.
//
//   npm run sqlx:prepare      (needs `npm run db:up`)
//
// 1. Applies migrations to the dev database with the zenvora-migrate tool
//    (it has no query! macros, so it compiles before the schema exists).
// 2. Deletes the old query files and makes the API crate recompile.
// 3. Compiles with SQLX_OFFLINE=false and SQLX_OFFLINE_DIR set, which makes
//    every sqlx::query! macro check its SQL against the database and write
//    its .sqlx/query-*.json file. Commit the result.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, rmSync, utimesSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const apiDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = join(apiDir, "Cargo.toml");
const offlineDir = join(apiDir, ".sqlx");

function cargo(args, env = {}) {
  execFileSync("cargo", args, { stdio: "inherit", env: { ...process.env, ...env } });
}

cargo(["run", "--quiet", "--manifest-path", manifest, "-p", "zenvora-migrate"]);

mkdirSync(offlineDir, { recursive: true });
for (const file of readdirSync(offlineDir)) {
  if (file.startsWith("query-") && file.endsWith(".json")) rmSync(join(offlineDir, file));
}
// Touch the crate roots so cargo re-expands every macro (cheaper than
// `cargo clean`, and it works while a built binary is running on Windows).
const now = new Date();
for (const root of ["src/lib.rs", "src/main.rs"]) utimesSync(join(apiDir, root), now, now);
cargo(["check", "--manifest-path", manifest, "-p", "zenvora-api", "--all-targets"], {
  SQLX_OFFLINE: "false",
  SQLX_OFFLINE_DIR: offlineDir,
});

const count = readdirSync(offlineDir).filter((f) => f.startsWith("query-")).length;
console.log(`sqlx offline data: ${count} queries in ${offlineDir}`);
