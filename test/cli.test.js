// End-to-end tests of the npm command: the Node wrapper and ste-lint.wasm.
// `npm test` builds ste-lint.wasm first. The dictionary comes from
// STE_LINT_DICTIONARY or .local/dictionary.tsv, as in the Rust tests.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const projectRoot = fileURLToPath(new URL("..", import.meta.url));
const command = path.join(projectRoot, "bin", "ste-lint.js");
const dictionary = path.resolve(process.env.STE_LINT_DICTIONARY ?? path.join(projectRoot, ".local", "dictionary.tsv"));

const workspace = mkdtempSync(path.join(tmpdir(), "ste-lint-cli-"));
mkdirSync(path.join(workspace, "docs"));
writeFileSync(path.join(workspace, "docs", "correct.md"), "Remove the cover.\n");
writeFileSync(path.join(workspace, "docs", "incorrect.md"), "Utilize the tool.\n");
after(() => rmSync(workspace, { recursive: true, force: true }));

function steLint(args, { env = {} } = {}) {
  const { STE_LINT_DICTIONARY: _, ...inherited } = process.env;
  return spawnSync(process.execPath, [command, ...args], {
    cwd: workspace,
    encoding: "utf8",
    env: { ...inherited, ...env },
  });
}

test("a correct file with a relative path passes", () => {
  const result = steLint(["--dictionary", dictionary, "docs/correct.md"]);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /1 file\(s\), 0 error\(s\)/);
});

test("an incorrect file fails and names the approved word", () => {
  const result = steLint(["--dictionary", dictionary, "docs"]);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stdout, /docs\/incorrect\.md:1: error: \[STE-1\.1\] "Utilize" is not approved, use: USE/);
});

test("the dictionary comes from STE_LINT_DICTIONARY, and an absolute path works", () => {
  const result = steLint([path.join(workspace, "docs", "correct.md")], { env: { STE_LINT_DICTIONARY: dictionary } });
  assert.equal(result.status, 0, result.stderr);
});

test("without a dictionary, the command tells how to make one", () => {
  const result = steLint(["docs"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /ste-lint extract ASD-STE100_ISSUE9\.pdf/);
});

test("--file checks the file, the same as a path argument", () => {
  const result = steLint(["--dictionary", dictionary, "--file", "docs/incorrect.md", "--file", "docs/correct.md"]);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stdout, /2 file\(s\)/);
  assert.match(result.stdout, /docs\/incorrect\.md:1: error/);
});

test("--file needs a value", () => {
  const result = steLint(["--dictionary", dictionary, "--file"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /--file needs a value/);
});

test("the experimental warning of WASI is not shown", () => {
  const result = steLint(["--dictionary", dictionary, "docs/correct.md"]);
  assert.doesNotMatch(result.stderr, /ExperimentalWarning/);
});

test("extract stops with a message on a file that is not the specification", () => {
  const notAPdf = path.join(workspace, "docs", "correct.md");
  const result = steLint(["extract", notAPdf, "-o", path.join(workspace, "out.tsv")]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /^ste-lint: /);
});

test("extract with no PDF uses the PDF in the cache, and does not download it", () => {
  const cache = path.join(workspace, "cache");
  mkdirSync(cache);
  // Not a real specification: the extract stops, but after it reads the cache.
  writeFileSync(path.join(cache, "ASD-STE100_ISSUE9.pdf"), "%PDF-1.4\n");
  const result = steLint(["extract", "-o", path.join(workspace, "out.tsv")], { env: { STE_LINT_CACHE: cache } });
  assert.match(result.stderr, /using .*ASD-STE100_ISSUE9\.pdf/);
  assert.doesNotMatch(result.stderr, /downloading/);
});

test("extract --refresh with a PDF stops with a message", () => {
  const result = steLint(["extract", "spec.pdf", "--refresh"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /--refresh applies only without a PDF/);
});
