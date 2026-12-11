// Runs the checker (ste-lint.wasm) under the WASI of Node.

import { existsSync } from "node:fs";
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

  // WASI gets the file system root. On Windows, each drive has its own root:
  // C:\ is /c, D:\ is /d, and so on. Thus the checker can read each drive.
  const preopens = filesystemRoots();
  const wasiCwd = toWasiPath(process.cwd());
  const wasiArgs = checkerArgs.map((arg) => (path.isAbsolute(arg) ? toWasiPath(arg) : arg));

  const wasi = new WASI({
    version: "preview1",
    args: ["ste-lint", ...wasiArgs],
    env: {
      PWD: wasiCwd,
      ...(process.env.STE_LINT_DICTIONARY && {
        STE_LINT_DICTIONARY: toWasiPath(path.resolve(process.env.STE_LINT_DICTIONARY)),
      }),
      ...(configJson !== null && {
        STE_LINT_CONFIG_JSON: configJson,
        STE_LINT_CONFIG_PATH: toWasiPath(configFile),
      }),
    },
    preopens,
    returnOnExit: true,
  });
  const wasm = await readFile(new URL("../ste-lint.wasm", import.meta.url));
  const instance = await WebAssembly.instantiate(await WebAssembly.compile(wasm), wasi.getImportObject());
  return wasi.start(instance);
}

const isWindows = process.platform === "win32";

/** The WASI roots: "/" on POSIX, and one root for each drive on Windows. */
function filesystemRoots() {
  if (!isWindows) return { "/": "/" };
  const roots = {};
  for (const letter of "ABCDEFGHIJKLMNOPQRSTUVWXYZ") {
    if (existsSync(`${letter}:\\`)) roots[`/${letter.toLowerCase()}`] = `${letter}:\\`;
  }
  return roots;
}

/** The WASI path of an absolute host path. A path that WASI can not reach, such as a UNC path, stays the same. */
function toWasiPath(hostPath) {
  if (!isWindows) return hostPath;
  const { root } = path.parse(hostPath);
  if (!/^[A-Za-z]:\\$/.test(root)) return hostPath;
  const rest = path.relative(root, hostPath).split(path.sep).join("/");
  return `/${root[0].toLowerCase()}/${rest}`;
}

function fail(message) {
  console.error(`ste-lint: ${message}`);
  return 2;
}
