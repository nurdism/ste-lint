// Finds and loads the ste-lint configuration. The checker (ste-lint.wasm) can
// not run JavaScript, thus this module loads the file and gives the checker
// the result as JSON. The checker validates each key.

import { existsSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

/** The names that `findConfig` looks for, in this sequence, in each directory. */
export const CONFIG_FILES = [
  "package.json",
  ".stelintrc",
  ".stelintrc.json",
  ".stelintrc.jsonc",
  ".stelintrc.js",
  ".stelintrc.mjs",
  ".stelintrc.cjs",
  ".stelintrc.ts",
  ".stelintrc.mts",
  ".stelintrc.cts",
  "ste-lint.config.json",
  "ste-lint.config.jsonc",
  "ste-lint.config.js",
  "ste-lint.config.mjs",
  "ste-lint.config.cjs",
  "ste-lint.config.ts",
  "ste-lint.config.mts",
  "ste-lint.config.cts",
];

/** The key of package.json that holds the configuration. */
export const PACKAGE_KEY = "ste-lint";

/**
 * Gives the configuration back without a change. It gives type checks and
 * completion in a JavaScript or TypeScript configuration file.
 *
 * @param {import("./config.js").Config} config
 */
export function defineConfig(config) {
  return config;
}

/**
 * The first configuration file in `start` or in a parent directory. The
 * search stops after the directory that holds `.git`, so a file outside the
 * repository does not apply.
 *
 * @param {string} start
 * @returns {string | null}
 */
export function findConfig(start = process.cwd()) {
  let directory = path.resolve(start);
  for (;;) {
    for (const name of CONFIG_FILES) {
      const file = path.join(directory, name);
      if (!isFile(file)) continue;
      if (name === "package.json" && !hasPackageKey(file)) continue;
      return file;
    }
    const parent = path.dirname(directory);
    if (parent === directory || existsSync(path.join(directory, ".git"))) return null;
    directory = parent;
  }
}

/**
 * Loads the configuration file `file`.
 *
 * @param {string} file
 * @returns {Promise<object>}
 */
export async function loadConfig(file) {
  const name = path.basename(file);
  const extension = path.extname(file);
  let config;
  if (name === "package.json") {
    config = JSON.parse(readFileSync(file, "utf8"))[PACKAGE_KEY];
  } else if (name === ".stelintrc" || extension === ".json" || extension === ".jsonc") {
    config = parseJsonc(readFileSync(file, "utf8"), file);
  } else if ([".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"].includes(extension)) {
    let module;
    try {
      module = await import(pathToFileURL(file).href);
    } catch (error) {
      if (error?.code === "ERR_UNKNOWN_FILE_EXTENSION" && extension.endsWith("ts")) {
        throw new Error(
          `${file}: this version of Node (${process.version}) can not load TypeScript. Use Node 22.18 or later, or a .js or .json configuration file`,
        );
      }
      throw new Error(`${file}: ${error?.message ?? error}`);
    }
    config = module.default ?? module;
    if (typeof config === "function") config = await config();
  } else {
    throw new Error(`${file}: the file type is not known. Use .json, .jsonc, .js, .mjs, .cjs, .ts, .mts, or .cts`);
  }
  if (config === null || typeof config !== "object" || Array.isArray(config)) {
    throw new Error(`${file}: the configuration must be an object`);
  }
  return config;
}

/**
 * JSON with comments (`//` and `/* *\/`) and trailing commas.
 *
 * @param {string} text
 * @param {string} file
 */
export function parseJsonc(text, file = "the configuration") {
  let out = "";
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === '"') {
      let j = i + 1;
      while (j < text.length && text[j] !== '"') j += text[j] === "\\" ? 2 : 1;
      out += text.slice(i, j + 1);
      i = j + 1;
    } else if (c === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i++;
    } else if (c === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      // Keep the line ends, so the line of an error stays correct.
      out += text.slice(i, end < 0 ? text.length : end + 2).replace(/[^\n]/g, " ");
      i = end < 0 ? text.length : end + 2;
    } else {
      out += c;
      i++;
    }
  }
  // Remove each trailing comma, but not a comma in a string.
  let clean = "";
  for (let j = 0; j < out.length; j++) {
    const c = out[j];
    if (c === '"') {
      let k = j + 1;
      while (k < out.length && out[k] !== '"') k += out[k] === "\\" ? 2 : 1;
      clean += out.slice(j, k + 1);
      j = k;
    } else if (c === "," && /^\s*[}\]]/.test(out.slice(j + 1))) {
      continue;
    } else {
      clean += c;
    }
  }
  try {
    return JSON.parse(clean);
  } catch (error) {
    throw new Error(`${file}: ${error.message}`);
  }
}

function isFile(file) {
  try {
    return statSync(file).isFile();
  } catch {
    return false;
  }
}

function hasPackageKey(file) {
  try {
    return Object.hasOwn(JSON.parse(readFileSync(file, "utf8")), PACKAGE_KEY);
  } catch {
    return false;
  }
}
