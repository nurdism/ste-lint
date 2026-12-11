/** A rule identifier. `ste-lint --list-rules` gives each one. */
export type RuleId =
  | "STE-1.1"
  | "STE-1.5"
  | "STE-1.6"
  | "STE-1.14"
  | "STE-3.4"
  | "STE-3.5"
  | "STE-3.6"
  | "STE-4.2"
  | "STE-5.1"
  | "STE-6.3"
  | "STE-6.6"
  | "STE-8.1"
  | "STE-GR-6"
  | "STE-GR-7"
  | "LONG-DASH"
  | "WORD";

/** The level of a rule. 0, 1, and 2 are the same as "off", "warning", and "error". */
export type Level = "off" | "warn" | "warning" | "error" | 0 | 1 | 2 | false;

export interface Limits {
  /** Rule 5.1: the maximum words in a procedural sentence. Default: 20. */
  proceduralWords?: number;
  /** Rule 6.3: the maximum words in a descriptive sentence. Default: 25. */
  descriptiveWords?: number;
  /** Rule 6.6: the maximum sentences in a paragraph. Default: 6. */
  paragraphSentences?: number;
}

/** Changes to a word list of the default list. */
export interface SetEdit {
  add?: string[];
  remove?: string[];
}

/** Changes to a word list that gives a replacement for each word. */
export interface MapEdit {
  add?: Record<string, string>;
  remove?: string[];
}

export interface Override {
  /** The files that this entry applies to: paths or globs, relative to the configuration file. */
  files: string | string[];
  procedural?: boolean;
  voice?: boolean;
  limits?: Limits;
  rules?: Partial<Record<RuleId | (string & {}), Level>>;
}

export interface Config {
  $schema?: string;
  /** The dictionary file, relative to the configuration file. `false`: check with no dictionary (rules 1.1, 1.5, and 1.6 do not apply). */
  dictionary?: string | false;
  /** Technical nouns and technical verbs (rules 1.5 and 1.12). The plural with "s" is also accepted. */
  terms?: string[];
  /** Files of technical terms: one term on each line, "#" starts a comment. */
  termsFiles?: string | string[];
  /** The files and directories to check when the command line gives none. Default: ["."]. */
  paths?: string | string[];
  /** Paths or globs that the checker does not read. */
  exclude?: string | string[];
  /** The file extensions to check in a directory. Default: ["md"]. */
  extensions?: string | string[];
  /** Directory names (globs) that the checker does not enter. Default: [".*", "node_modules", "target"]. */
  skipDirs?: string | string[];
  /** An unknown word is an error (the same as rules: { "STE-1.5": "error" }). */
  strict?: boolean;
  /** Also report the passive voice with no agent, as a warning. */
  voice?: boolean;
  /** Give exit code 1 when only warnings occur. */
  warningsAsErrors?: boolean;
  /** Print only the summary. */
  quiet?: boolean;
  /** Apply the procedural sentence limit to each file. */
  procedural?: boolean;
  /** The report format. Default: "text". */
  format?: "text" | "json" | "github";
  limits?: Limits;
  /** The level of each rule. The "STE-" prefix is optional. */
  rules?: Partial<Record<RuleId | (string & {}), Level>>;
  /** Words or phrases that this project does not permit, with the text to use. Rule "WORD". */
  words?: Record<string, string>;
  /** The word lists of the rules. An array or an object replaces the full list. */
  lists?: {
    contractions?: SetEdit | string[];
    gendered?: SetEdit | string[];
    latin?: MapEdit | Record<string, string>;
    spelling?: MapEdit | Record<string, string>;
  };
  /** Settings for some files. Each entry that matches a file applies, in sequence. */
  overrides?: Override[];
}

export declare function defineConfig(config: Config): Config;
export declare function findConfig(start?: string): string | null;
export declare function loadConfig(file: string): Promise<Config>;
export declare function parseJsonc(text: string, file?: string): unknown;
export declare const CONFIG_FILES: readonly string[];
export declare const PACKAGE_KEY: "ste-lint";
