#!/usr/bin/env node
// The ste-lint command. `ste-lint extract` makes the dictionary file. Each
// other command goes to the checker, a WebAssembly (WASI) build of the Rust
// source in src/.

import path from "node:path";

const [command, ...rest] = process.argv.slice(2);

if (command === "extract") {
  process.exitCode = await extract(rest);
} else if (command === "init") {
  process.exitCode = await init(rest);
} else {
  const { runChecker } = await import("../lib/run.js");
  process.exitCode = await runChecker(process.argv.slice(2));
}

async function extract(args) {
  const usage =
    "usage: ste-lint extract [ASD-STE100_ISSUE9.pdf] [-o ste-dictionary.tsv] [--refresh]\n" +
    "Without a PDF, the command downloads the specification from asd-ste100.org one time, and keeps it in the cache.\n" +
    "--refresh downloads it again. STE_LINT_CACHE sets the cache directory.";
  let pdfPath = null;
  let refresh = false;
  let outputPath = "ste-dictionary.tsv";
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === "-o" || arg === "--output") {
      outputPath = args[++i];
      if (!outputPath) return fail(`${arg} needs a file path\n${usage}`);
    } else if (arg === "--refresh") {
      refresh = true;
    } else if (arg === "-h" || arg === "--help") {
      console.log(usage);
      return 0;
    } else if (arg.startsWith("-") || pdfPath !== null) {
      return fail(`unexpected argument: ${arg}\n${usage}`);
    } else {
      pdfPath = arg;
    }
  }
  const { extractDictionary, downloadSpecification } = await import("../lib/extract.js");
  if (refresh && pdfPath !== null) return fail(`--refresh applies only without a PDF\n${usage}`);
  try {
    pdfPath ??= await downloadSpecification({ refresh });
    await extractDictionary(path.resolve(pdfPath), path.resolve(outputPath));
    return 0;
  } catch (error) {
    return fail(error.message);
  }
}

async function init(args) {
  const usage = "usage: ste-lint init [--json|--js|--ts] [--force]";
  let kind = "json";
  let force = false;
  for (const arg of args) {
    if (arg === "--json" || arg === "--js" || arg === "--ts") kind = arg.slice(2);
    else if (arg === "--force") force = true;
    else if (arg === "-h" || arg === "--help") {
      console.log(usage);
      return 0;
    } else return fail(`unexpected argument: ${arg}\n${usage}`);
  }
  const { CONFIG_FILES, PACKAGE_KEY } = await import("../lib/config.js");
  const { existsSync, readFileSync, writeFileSync } = await import("node:fs");
  const present = CONFIG_FILES.filter((name) => {
    if (!existsSync(name)) return false;
    if (name !== "package.json") return true;
    try {
      return Object.hasOwn(JSON.parse(readFileSync(name, "utf8")), PACKAGE_KEY);
    } catch {
      return false;
    }
  });
  if (present.length > 0 && !force) {
    return fail(`a configuration file is already here: ${present.join(", ")}. Use --force to write a new one`);
  }
  const settings = {
    paths: ["."],
    exclude: [],
    terms: [],
    strict: false,
    rules: {},
    words: {},
    overrides: [],
  };
  const body = JSON.stringify(settings, null, 2);
  const files = {
    json: [".stelintrc.json", JSON.stringify({ $schema: "https://unpkg.com/ste-lint/schema.json", ...settings }, null, 2) + "\n"],
    js: ["ste-lint.config.mjs", `/** @type {import("ste-lint").Config} */\nexport default ${body};\n`],
    ts: ["ste-lint.config.ts", `import type { Config } from "ste-lint";\n\nexport default ${body} satisfies Config;\n`],
  };
  const [name, text] = files[kind];
  writeFileSync(name, text);
  console.log(`ste-lint: wrote ${name}`);
  return 0;
}

function fail(message) {
  console.error(`ste-lint: ${message}`);
  return 2;
}
