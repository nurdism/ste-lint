#!/usr/bin/env node
// The ste-lint command. `ste-lint extract` makes the dictionary file. Each
// other command goes to the checker, a WebAssembly (WASI) build of the Rust
// source in src/.

import path from "node:path";

const [command, ...rest] = process.argv.slice(2);

if (command === "extract") {
  process.exitCode = await extract(rest);
} else {
  const { runChecker } = await import("../lib/run.js");
  process.exitCode = await runChecker(process.argv.slice(2));
}

async function extract(args) {
  const usage = "usage: ste-lint extract <ASD-STE100_ISSUE9.pdf> [-o ste-dictionary.tsv]";
  let pdfPath = null;
  let outputPath = "ste-dictionary.tsv";
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === "-o" || arg === "--output") {
      outputPath = args[++i];
      if (!outputPath) return fail(`${arg} needs a file path\n${usage}`);
    } else if (arg === "-h" || arg === "--help") {
      console.log(usage);
      return 0;
    } else if (arg.startsWith("-") || pdfPath !== null) {
      return fail(`unexpected argument: ${arg}\n${usage}`);
    } else {
      pdfPath = arg;
    }
  }
  if (pdfPath === null) return fail(usage);
  const { extractDictionary } = await import("../lib/extract.js");
  try {
    await extractDictionary(path.resolve(pdfPath), path.resolve(outputPath));
    return 0;
  } catch (error) {
    return fail(error.message);
  }
}

function fail(message) {
  console.error(`ste-lint: ${message}`);
  return 2;
}
