// Runs the checker (ste-lint.wasm) under the WASI of Node.

import { readFile } from "node:fs/promises";
import path from "node:path";

/** Runs the checker with `args` and gives its exit code. */
export async function runChecker(args) {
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
  const wasiArgs = args.map((arg) => (path.isAbsolute(arg) ? toWasiPath(arg, root) : arg));

  const wasi = new WASI({
    version: "preview1",
    args: ["ste-lint", ...wasiArgs],
    env: {
      PWD: wasiCwd,
      ...(process.env.STE_LINT_DICTIONARY && {
        STE_LINT_DICTIONARY: toWasiPath(path.resolve(process.env.STE_LINT_DICTIONARY), root),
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
