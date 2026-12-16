#!/usr/bin/env node
// Documentation-tooling glue, permitted by AGENTS.md ("Rust Standards"). It
// wires the pinned Ajv to files for `cargo xtask documentation-integrity-check`
// and judges nothing: no validation rule, policy, or product logic lives here.
// The Rust runner in xtask/src/documentation_integrity/execution/
// witness_schema.rs decides what every answer means.
//
// Usage:
//   keep-witness-schema --version
//   keep-witness-schema SCHEMA FIXTURE...
//
// The schema is compiled once as JSON Schema Draft 2020-12 in strict mode,
// with type coercion, defaults, and additional-property removal off, so Ajv
// never changes the data it validates. Each fixture is then validated in the
// order given, and one line per fixture goes to stdout:
//   {"path":"FIXTURE","valid":true}   or   {"path":"FIXTURE","valid":false}
// Ajv's errors for an invalid fixture go to stderr.
//
// Exit codes:
//   0  every fixture is valid
//   1  at least one fixture is invalid (an expected rejection)
//   2  the schema does not compile; no fixture is judged
//   3  any other failure: bad arguments, an unreadable file, bytes that are
//      not UTF-8, text that is not JSON, or an installed copy of this adapter
//      that differs from the repository's

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";

const CONTRACT = "keep-witness-schema 1";
const REPOSITORY_COPY = "scripts/documentation-tools/keep-witness-schema.mjs";

class InfrastructureFailure extends Error {}

function read(path) {
  try {
    return readFileSync(path);
  } catch (error) {
    throw new InfrastructureFailure(`${path}: ${error.message}`);
  }
}

function readJson(path) {
  try {
    const text = new TextDecoder("utf-8", { fatal: true }).decode(read(path));
    return JSON.parse(text);
  } catch (error) {
    if (error instanceof InfrastructureFailure) throw error;
    throw new InfrastructureFailure(`${path}: ${error.message}`);
  }
}

// The check runs with the repository snapshot as its working directory, so a
// stale installed copy is refused instead of silently run.
function requireCurrentInstallation() {
  const installed = read(fileURLToPath(import.meta.url));
  if (!installed.equals(read(REPOSITORY_COPY))) {
    throw new InfrastructureFailure(
      `the installed adapter differs from ${REPOSITORY_COPY}; rerun scripts/install_documentation_tools.sh`,
    );
  }
}

function version() {
  const ajv = createRequire(import.meta.url)("ajv/package.json");
  process.stdout.write(`${CONTRACT} (ajv ${ajv.version})\n`);
  return 0;
}

function validateAll(schemaPath, fixtures) {
  requireCurrentInstallation();
  const ajv = new Ajv2020({
    strict: true,
    allErrors: true,
    coerceTypes: false,
    useDefaults: false,
    removeAdditional: false,
  });
  const schema = readJson(schemaPath);
  let validate;
  try {
    validate = ajv.compile(schema);
  } catch (error) {
    process.stderr.write(`${schemaPath}: ${error.message}\n`);
    return 2;
  }
  let status = 0;
  for (const path of fixtures) {
    const valid = validate(readJson(path));
    if (!valid) {
      status = 1;
      process.stderr.write(`${path}: ${JSON.stringify(validate.errors)}\n`);
    }
    process.stdout.write(`${JSON.stringify({ path, valid })}\n`);
  }
  return status;
}

function main(argv) {
  if (argv.length === 1 && argv[0] === "--version") return version();
  if (argv.length < 2) {
    throw new InfrastructureFailure(
      "usage: keep-witness-schema --version | keep-witness-schema SCHEMA FIXTURE...",
    );
  }
  const [schemaPath, ...fixtures] = argv;
  return validateAll(schemaPath, fixtures);
}

try {
  process.exitCode = main(process.argv.slice(2));
} catch (error) {
  const kind = error instanceof InfrastructureFailure ? "" : "unexpected failure: ";
  process.stderr.write(`keep-witness-schema: ${kind}${error.message}\n`);
  process.exitCode = 3;
}
