// Runs the checker (ste-lint.wasm) under the WASI of Node.

import { readFile } from "node:fs/promises";
import path from "node:path";
import { findConfig, loadConfig } from "./config.js";

/** Runs the checker with `args` and gives its exit code. */
export async function runChecker(args) {
  // The checker can not run JavaScript, thus this function finds and loads
  // the configuration file and gives it to the checker as JSON.
  let configFile = null;
  const checkerArgs = [];
  let noConfig = false;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--config") {
      configFile = args[++i];
      if (!configFile) return fail("--config needs a file path");
      configFile = path.resolve(configFile);
    } else if (args[i].startsWith("--config=")) {
      configFile = path.resolve(args[i].slice("--config=".length));
    } else {
      if (args[i] === "--no-config") noConfig = true;
      checkerArgs.push(args[i]);
    }
  }
  if (!noConfig && configFile === null && !checkerArgs.includes("--list-rules")) configFile = findConfig();
  let configJson = null;
  if (!noConfig && configFile !== null) {
    try {
      configJson = JSON.stringify(await loadConfig(configFile));
    } catch (error) {
      return fail(error.message);
    }
  }

  // Node marks WASI as experimental and prints a warning when it loads. The
  // checker uses only the stable preview1 calls, thus the warning tells the
  // user nothing. Only that one warning is removed.
  const emitWarning = process.emitWarning;
  process.emitWarning = (warning, ...more) => {
    const type = typeof more[0] === "string" ? more[0] : more[0]?.type;
    if (type === "ExperimentalWarning" && String(warning).startsWith("WASI")) return;
    emitWarning.call(process, warning, ...more);
  };
  const { WASI } = await import("node:wasi");
  process.emitWarning = emitWarning;

  // WASI gets the file system root of the current directory. On Windows that
  // is the drive of the current directory, thus a path on a different drive
  // can not be read.
  const cwd = process.cwd();
  const root = path.parse(cwd).root;
  const wasiCwd = `/${path.relative(root, cwd).split(path.sep).join("/")}`;
  const wasiArgs = checkerArgs.map((arg) => (path.isAbsolute(arg) ? toWasiPath(arg, root) : arg));

  const wasi = new WASI({
    version: "preview1",
    args: ["ste-lint", ...wasiArgs],
    env: {
      PWD: wasiCwd,
      ...(process.env.STE_LINT_DICTIONARY && {
        STE_LINT_DICTIONARY: toWasiPath(path.resolve(process.env.STE_LINT_DICTIONARY), root),
      }),
      ...(configJson !== null && {
        STE_LINT_CONFIG_JSON: configJson,
        STE_LINT_CONFIG_PATH: toWasiPath(configFile, root),
      }),
    },
    preopens: { "/": root },
    returnOnExit: true,
  });
  const wasm = await readFile(new URL("../ste-lint.wasm", import.meta.url));
  const instance = await WebAssembly.instantiate(await WebAssembly.compile(wasm), wasi.getImportObject());
  return wasi.start(instance);
}

/** The WASI path of an absolute host path on the drive of `root`. */
function toWasiPath(hostPath, root) {
  if (path.parse(hostPath).root !== root) return hostPath;
  return `/${path.relative(root, hostPath).split(path.sep).join("/")}`;
}

function fail(message) {
  console.error(`ste-lint: ${message}`);
  return 2;
}
