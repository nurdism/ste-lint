// Runs the checker (ste-lint.wasm) under the WASI of Node.

import { existsSync, readdirSync } from "node:fs";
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
  const imports = wasi.getImportObject();
  // STE_LINT_READDIR_SHIM=1 turns the shim on, on each system, for the tests.
  const shim = isWindows || process.env.STE_LINT_READDIR_SHIM === "1" ? readdirShim(imports, preopens) : null;
  const instance = await WebAssembly.instantiate(await WebAssembly.compile(wasm), imports);
  shim?.attach(instance.exports.memory);
  return wasi.start(instance);
}

const ENOSYS = 52;
const EBADF = 8;

/**
 * Node can not read a directory through WASI on Windows: fd_readdir gives
 * ENOSYS. This shim records the host path of each file descriptor that
 * path_open makes. When fd_readdir gives ENOSYS, the shim reads the directory
 * with Node and writes the WASI directory entries itself.
 */
function readdirShim(imports, preopens) {
  const wasiImports = imports.wasi_snapshot_preview1 ?? imports.wasi_unstable;
  const hostPaths = new Map();
  // The preopened directories get the file descriptors 3, 4, and so on, in
  // the sequence of the preopens object.
  Object.values(preopens).forEach((hostPath, i) => hostPaths.set(3 + i, hostPath));
  let memory = null;
  const forceShim = process.env.STE_LINT_READDIR_SHIM === "1";

  const { path_open, fd_close, fd_readdir } = wasiImports;
  wasiImports.path_open = (dirFd, dirFlags, pathPtr, pathLen, ...rest) => {
    const result = path_open(dirFd, dirFlags, pathPtr, pathLen, ...rest);
    const fdOut = rest[rest.length - 1];
    const base = hostPaths.get(dirFd);
    if (result === 0 && base !== undefined) {
      const relative = Buffer.from(memory.buffer, pathPtr, pathLen).toString("utf8");
      const fd = new DataView(memory.buffer).getUint32(fdOut, true);
      hostPaths.set(fd, path.resolve(base, relative));
    }
    return result;
  };
  wasiImports.fd_close = (fd) => {
    hostPaths.delete(fd);
    return fd_close(fd);
  };
  wasiImports.fd_readdir = (fd, bufPtr, bufLen, cookie, bufUsedPtr) => {
    if (!forceShim) {
      const result = fd_readdir(fd, bufPtr, bufLen, cookie, bufUsedPtr);
      if (result !== ENOSYS) return result;
    }
    const hostPath = hostPaths.get(fd);
    if (hostPath === undefined) return EBADF;
    let entries;
    try {
      entries = readdirSync(hostPath, { withFileTypes: true });
    } catch {
      return EBADF;
    }
    // Each entry: d_next (u64), d_ino (u64), d_namlen (u32), d_type (u8),
    // three bytes of padding, then the name. A full buffer can cut the last
    // entry. The caller then asks again with a larger buffer.
    const out = Buffer.from(memory.buffer, bufPtr, bufLen);
    let used = 0;
    for (let i = Number(cookie); i < entries.length && used < bufLen; i++) {
      const entry = entries[i];
      const name = Buffer.from(entry.name, "utf8");
      const record = Buffer.alloc(24 + name.length);
      record.writeBigUInt64LE(BigInt(i + 1), 0);
      record.writeBigUInt64LE(0n, 8);
      record.writeUInt32LE(name.length, 16);
      record.writeUInt8(entry.isDirectory() ? 3 : entry.isFile() ? 4 : entry.isSymbolicLink() ? 7 : 0, 20);
      name.copy(record, 24);
      used += record.copy(out, used, 0, Math.min(record.length, bufLen - used));
    }
    new DataView(memory.buffer).setUint32(bufUsedPtr, used, true);
    return 0;
  };
  return {
    attach(exportedMemory) {
      memory = exportedMemory;
    },
  };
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
