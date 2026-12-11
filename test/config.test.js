// End-to-end tests of the configuration: each file format, the search, the
// options, and the report formats.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { parseJsonc } from "../lib/config.js";

const projectRoot = fileURLToPath(new URL("..", import.meta.url));
const command = path.join(projectRoot, "bin", "ste-lint.js");
const dictionary = path.resolve(process.env.STE_LINT_DICTIONARY ?? path.join(projectRoot, ".local", "dictionary.tsv"));

const roots = [];
after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));

/** A new project with a .git directory, so the search stops in it. */
function project(files) {
  const root = mkdtempSync(path.join(tmpdir(), "ste-lint-config-"));
  roots.push(root);
  mkdirSync(path.join(root, ".git"));
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return root;
}

function steLint(cwd, args) {
  const { STE_LINT_DICTIONARY: _, ...env } = process.env;
  return spawnSync(process.execPath, [command, ...args], {
    cwd,
    encoding: "utf8",
    env: { ...env, STE_LINT_DICTIONARY: dictionary },
  });
}

const BAD = "Utilize the tool.\n";
const OFF = JSON.stringify({ rules: { "STE-1.1": "off" } });

for (const [name, text] of [
  [".stelintrc", OFF],
  [".stelintrc.json", OFF],
  [".stelintrc.jsonc", `{\n  // a comment\n  "rules": { "STE-1.1": "off", },\n}`],
  [".stelintrc.js", `export default ${OFF};`],
  [".stelintrc.mjs", `export default () => (${OFF});`],
  [".stelintrc.cjs", `module.exports = ${OFF};`],
  [".stelintrc.ts", `const config: { rules: Record<string, string> } = ${OFF};\nexport default config;`],
  ["ste-lint.config.mjs", `export default ${OFF};`],
  ["package.json", JSON.stringify({ name: "x", "ste-lint": { rules: { "STE-1.1": "off" } } })],
]) {
  // Node 22.18 and later strip the types of a TypeScript file.
  const skip = /\.[mc]?ts$/.test(name) && !process.features.typescript && "this Node can not load TypeScript";
  test(`the checker reads ${name}`, { skip }, () => {
    const root = project({ [name]: text, "doc.md": BAD });
    const result = steLint(root, ["doc.md"]);
    assert.equal(result.status, 0, result.stdout + result.stderr);
  });
}

test("the search finds the file in a parent directory, and paths start at the file", () => {
  const root = project({
    ".stelintrc.json": JSON.stringify({ paths: ["docs"], exclude: ["docs/legacy"] }),
    "docs/a.md": "Remove the cover.\n",
    "docs/legacy/b.md": BAD,
    "docs/sub/c.md": "Remove the cover.\n",
  });
  const result = steLint(path.join(root, "docs", "sub"), []);
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stdout, /2 file\(s\), 0 error/);
});

test("--config, --no-config, and --rule", () => {
  const root = project({ "my.json": OFF, "doc.md": BAD, ".stelintrc.json": "{}" });
  assert.equal(steLint(root, ["--config", "my.json", "doc.md"]).status, 0);
  assert.equal(steLint(root, ["doc.md"]).status, 1);
  assert.equal(steLint(root, ["--config", "my.json", "--no-config", "doc.md"]).status, 1);
  assert.equal(steLint(root, ["--rule", "1.1=off", "doc.md"]).status, 0);
});

test("an unknown key stops the checker and names the file", () => {
  const root = project({ ".stelintrc.json": `{ "strictt": true }`, "doc.md": BAD });
  const result = steLint(root, ["doc.md"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /\.stelintrc\.json: "strictt" is not a configuration key/);
});

test("overrides, words, and the disable marker", () => {
  const root = project({
    ".stelintrc.json": JSON.stringify({
      words: { "make sure": "do a check" },
      overrides: [{ files: ["**/CHANGELOG.md"], rules: { "STE-1.1": "off" } }],
    }),
    "CHANGELOG.md": BAD,
    "doc.md": "Make sure that the cover is closed.\n",
    "marked.md": "<!-- ste: disable STE-1.1 -->\n\nUtilize the tool.\n",
  });
  const result = steLint(root, ["--format", "json"]);
  const report = JSON.parse(result.stdout);
  assert.equal(report.files, 3);
  assert.deepEqual(
    report.findings.map((f) => [f.file, f.rule]),
    [["doc.md", "WORD"]],
  );
});

test("--format github writes workflow commands", () => {
  const root = project({ "doc.md": BAD });
  const result = steLint(root, ["--format", "github", "doc.md"]);
  assert.match(result.stdout, /^::error file=doc\.md,line=1,title=ste-lint STE-1\.1::/m);
});

test("--print-config gives the configuration that applies", () => {
  const root = project({ ".stelintrc.json": JSON.stringify({ strict: true, limits: { descriptiveWords: 30 } }) });
  const result = steLint(root, ["--print-config", "--rule", "LONG-DASH=error"]);
  assert.equal(result.status, 0, result.stderr);
  const config = JSON.parse(result.stdout);
  assert.equal(config.configFile.endsWith(".stelintrc.json"), true);
  assert.equal(config.rules["STE-1.5"], "error");
  assert.equal(config.rules["LONG-DASH"], "error");
  assert.equal(config.limits.descriptiveWords, 30);
});

test("--list-rules names each rule", () => {
  const result = steLint(projectRoot, ["--list-rules"]);
  assert.equal(result.status, 0);
  assert.match(result.stdout, /^STE-1\.1 /m);
  assert.match(result.stdout, /^LONG-DASH +off/m);
});

test("init writes a configuration that the checker accepts", () => {
  const kinds = [["--json", ".stelintrc.json"], ["--js", "ste-lint.config.mjs"], ["--ts", "ste-lint.config.ts"]];
  for (const [flag, name] of kinds.filter(([flag]) => flag !== "--ts" || process.features.typescript)) {
    const root = project({ "doc.md": "Remove the cover.\n" });
    const init = steLint(root, ["init", flag]);
    assert.equal(init.status, 0, init.stderr);
    assert.ok(readFileSync(path.join(root, name), "utf8").length > 0);
    const check = steLint(root, []);
    assert.equal(check.status, 0, check.stdout + check.stderr);
    assert.equal(steLint(root, ["init"]).status, 2, "a second init must stop");
  }
});

test("parseJsonc keeps a comma and a comment marker in a string", () => {
  assert.deepEqual(parseJsonc(`{"a": "x,]", "b": "// no", /* c */ "c": [1,],}`), { a: "x,]", b: "// no", c: [1] });
});

/** Runs the command with no dictionary in the environment. */
function steLintNoDictionary(cwd, args) {
  const { STE_LINT_DICTIONARY: _, ...env } = process.env;
  return spawnSync(process.execPath, [command, ...args], { cwd, encoding: "utf8", env });
}

test("--no-dictionary applies only the rules that need no dictionary", () => {
  const root = project({ "doc.md": "Utilize the tool; it works.\n" });
  const missing = steLintNoDictionary(root, ["doc.md"]);
  assert.equal(missing.status, 2);
  assert.match(missing.stderr, /--no-dictionary/);

  const result = steLintNoDictionary(root, ["--no-dictionary", "--format", "json", "doc.md"]);
  assert.equal(result.status, 1, result.stderr);
  const report = JSON.parse(result.stdout);
  assert.equal(report.dictionary, false);
  assert.deepEqual(report.findings.map((f) => f.rule), ["STE-8.1"]);

  const text = steLintNoDictionary(root, ["--no-dictionary", "doc.md"]);
  assert.match(text.stdout, /no dictionary, thus rules 1\.1, 1\.5, and 1\.6 did not apply/);
});

test('"dictionary": false in the configuration, and STE_LINT_DICTIONARY turns it on again', () => {
  const root = project({ ".stelintrc.json": `{ "dictionary": false }`, "doc.md": BAD });
  assert.equal(steLintNoDictionary(root, ["doc.md"]).status, 0);
  assert.equal(steLint(root, ["doc.md"]).status, 1);
});
