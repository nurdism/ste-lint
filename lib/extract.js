// Makes the dictionary file of ste-lint from the ASD-STE100 Issue 9 PDF.
//
// ASD owns the copyright of the specification, thus ste-lint does not contain
// the dictionary. Each user makes it one time from their own copy:
//
//     ste-lint extract ASD-STE100_ISSUE9.pdf [-o ste-dictionary.tsv]
//
// Without a PDF, `ste-lint extract` downloads the specification from the ASD
// site (SPEC_URL) one time, and keeps it in the cache (cacheDirectory). The
// next extract uses the cached file. `--refresh` downloads it again.
//
// Part 2 of the specification is a four column table:
//
//     | Word | Approved meaning / ALTERNATIVES | STE EXAMPLE | Non-STE example |
//
// Facts that this script depends on, each one verified against Issue 9:
//
//   * The column offsets are not constant. Page 264 puts the word column at
//     x=50.4 and the meaning column at x=158.4. Page 377 puts them at x=72.0
//     and x=180.0. Thus the script finds the columns on each page.
//   * The word column is always bold.
//   * An UPPERCASE headword is approved. A lowercase headword is not approved,
//     and column 2 gives its approved alternatives.
//   * A headword can wrap: "anticlockwise" on one line, "(adv)" on the next.
//   * Verb and adjective forms follow the headword on their own lines:
//     "SHOW (v)," / "SHOWS," / "SHOWED," / "SHOWN"
//     "GOOD (adj)" / "(BETTER," / "BEST)"
//
// Output columns: word, part of speech, approved (0 or 1), other forms,
// alternatives, note. A pipe divides each list.

import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

/** The ASD-STE100 Issue 9 specification on the site of ASD. */
export const SPEC_URL = "https://www.asd-ste100.org/assets/files/ASD-STE100_ISSUE9.pdf";

// The body of a page, as distances from the top of the page.
const TOP_Y = 88.0;
const BOTTOM_Y = 715.0;
const POS = "n|v|adj|adv|prep|pron|conj|art|int|abbr|num|TN";

const HEADWORD = new RegExp(
  `^(?<word>[A-Za-z][A-Za-z0-9\\-'’/.]*(?:\\s[A-Za-z0-9\\-'’/.]+)*)\\s*\\((?<pos>${POS})\\)\\s*,?\\s*$`,
);
const ALTERNATIVE = new RegExp(
  `(?<word>[A-Z][A-Z0-9\\-'’/.]*(?:\\s[A-Z0-9\\-'’/.]+){0,3})\\s*\\((?<pos>${POS})\\)`,
  "g",
);
const FORM_TOKEN = /[A-Z][A-Z0-9\-'’]+(?:\s[A-Z][A-Z0-9\-'’]+)*/g;
const LETTER = /\p{L}/u;

const roundToTenth = (value) => Math.round(value * 10) / 10;
const collapseSpaces = (text) => text.replace(/\s+/g, " ").trim();
const unique = (values) => [...new Set(values)];

/** The text spans of a page, with the position of their top left corner. */
async function pageSpans(page) {
  // The operator list loads the fonts, which give the font name ("Arial-BoldMT").
  await page.getOperatorList();
  const height = page.getViewport({ scale: 1 }).height;
  const content = await page.getTextContent();
  const spans = [];
  for (const item of content.items) {
    const text = item.str.trim();
    if (!text) continue;
    const font = page.commonObjs.get(item.fontName);
    const size = Math.hypot(item.transform[2], item.transform[3]);
    spans.push({
      x: item.transform[4],
      // The baseline goes up from the bottom of the page. The top of the span is one ascent above it.
      y: height - item.transform[5] - (font.ascent ?? 0.9) * size,
      text,
      bold: (font.name ?? "").includes("Bold"),
    });
  }
  return spans;
}

/** The spans of the table body, in reading order. */
function bodyRows(spans) {
  return spans
    .filter((span) => span.y >= TOP_Y && span.y <= BOTTOM_Y)
    .sort((a, b) => roundToTenth(a.y) - roundToTenth(b.y) || a.x - b.x);
}

/** The x offset of the word column and of the meaning column. */
function detectColumns(rows) {
  const boldX = rows.filter((row) => row.bold).map((row) => row.x);
  if (boldX.length === 0) return null;
  const wordX = Math.min(...boldX);
  const later = rows.filter((row) => row.x > wordX + 55).map((row) => roundToTenth(row.x));
  if (later.length === 0) return null;
  return { wordX, meaningX: Math.min(...later) };
}

/** Joins a headword line with its wrapped part of speech. */
function joinWrappedHeadwords(lines) {
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const { y, text } = lines[i];
    if (!text.includes("(") && i + 1 < lines.length && lines[i + 1].text.startsWith("(")) {
      out.push({ y, text: `${text} ${lines[i + 1].text}` });
      i++;
    } else {
      out.push({ y, text });
    }
  }
  return out;
}

async function readEntries(pdfPath, log) {
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  const data = new Uint8Array(await readFile(pdfPath));
  const document = await pdfjs.getDocument({ data, verbosity: 0, fontExtraProperties: true }).promise;

  const entries = [];
  const unread = [];
  let dictionaryPages = 0;

  for (let number = 1; number <= document.numPages; number++) {
    const page = await document.getPage(number);
    const spans = await pageSpans(page);
    const pageText = spans.map((span) => span.text).join("\n");
    if (!pageText.includes("Part 2 - Dictionary") || !/Page 2-1-[A-Z]/.test(pageText)) continue;
    dictionaryPages++;

    const rows = bodyRows(spans);
    const columns = detectColumns(rows);
    if (columns === null) continue;
    const { wordX, meaningX } = columns;

    const wordLines = joinWrappedHeadwords(
      rows.filter((row) => Math.abs(row.x - wordX) < 8 && row.bold).map(({ y, text }) => ({ y, text })),
    );
    const meaningRows = rows.filter((row) => meaningX - 4 <= row.x && row.x < meaningX + 60);

    const pageEntries = [];
    let current = null;
    for (const { y, text } of wordLines) {
      const match = HEADWORD.exec(text);
      if (match) {
        const word = collapseSpaces(match.groups.word);
        current = {
          word,
          pos: match.groups.pos,
          approved: word.toUpperCase() === word && LETTER.test(word),
          forms: [],
          alternatives: [],
          meaning: "",
          page: number,
          top: y,
          bottom: BOTTOM_Y,
          meaningTexts: [],
        };
        pageEntries.push(current);
      } else if (current !== null) {
        current.forms.push(...[...text.matchAll(FORM_TOKEN)].map((m) => m[0]).filter((form) => form.length > 1));
      } else {
        unread.push(`p${number}: ${JSON.stringify(text)}`);
      }
    }

    for (let i = 0; i + 1 < pageEntries.length; i++) {
      pageEntries[i].bottom = pageEntries[i + 1].top - 1;
    }

    // The last entry whose rows hold the line owns it.
    for (const row of meaningRows) {
      const owner = pageEntries.findLast((entry) => entry.top - 12 <= row.y && row.y <= entry.bottom);
      owner?.meaningTexts.push(row.text);
    }

    for (const entry of pageEntries) {
      const blob = collapseSpaces(entry.meaningTexts.join(" "));
      entry.alternatives = [...blob.matchAll(ALTERNATIVE)].map((m) => ({
        word: m.groups.word.trim(),
        pos: m.groups.pos,
      }));
      entry.meaning = blob.replace(ALTERNATIVE, "").trim().replace(/^[ .,]+|[ .,]+$/g, "");
    }
    entries.push(...pageEntries);
  }

  if (dictionaryPages === 0) {
    throw new Error(`no Part 2 dictionary page found in ${pdfPath}. Is it the ASD-STE100 Issue 9 specification?`);
  }

  // Joins an entry whose forms continued onto the next page.
  const merged = [];
  for (const entry of entries) {
    const previous = merged.at(-1);
    if (
      previous &&
      entry.word === previous.word &&
      entry.pos === previous.pos &&
      entry.page === previous.page + 1
    ) {
      previous.forms.push(...entry.forms);
      previous.alternatives.push(...entry.alternatives);
      previous.meaning = `${previous.meaning} ${entry.meaning}`.trim();
      continue;
    }
    merged.push(entry);
  }

  for (const entry of merged) {
    const seen = new Set([`${entry.word.toUpperCase()}\t${entry.pos}`]);
    entry.alternatives = entry.alternatives.filter((alternative) => {
      const key = `${alternative.word}\t${alternative.pos}`;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
    entry.forms = unique(entry.forms);
  }

  const approved = merged.filter((entry) => entry.approved).length;
  log(`dictionary pages: ${dictionaryPages}, entries: ${merged.length}, approved: ${approved}`);
  if (unread.length > 0) {
    log(`lines that the extraction did not read: ${unread.length}`);
    for (const line of unread) log(`   ${line}`);
  }
  return merged;
}

/** The text of the dictionary file. */
function dictionaryText(entries) {
  const clean = (value) => (value ?? "").replace(/[\t\r\n]+/g, " ").trim();
  const rows = new Set();
  for (const entry of entries) {
    const word = clean(entry.word).toLowerCase();
    if (!word || !/^[a-z][a-z0-9 \-'’/.]*$/.test(word)) continue;
    // Keep the sequence of the dictionary. It prints the verb forms as the
    // third person singular, then the simple past, then the past participle.
    // `SHOW (v), SHOWS, SHOWED, SHOWN` gives the past participle "shown" as
    // the last form. A sort would destroy that meaning, and the checker
    // would read "shows" as the past participle.
    const forms = unique(entry.forms.map(clean).filter(Boolean).map((form) => form.toLowerCase())).join("|");
    const alternatives = entry.alternatives
      .filter((alternative) => clean(alternative.word))
      .map((alternative) => `${clean(alternative.word)}:${alternative.pos}`)
      .join("|");
    rows.add(
      [word, entry.pos, entry.approved ? "1" : "0", forms, alternatives, clean(entry.meaning).slice(0, 160)].join("\t"),
    );
  }
  const sorted = [...rows].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  return [
    "# ASD-STE100 Issue 9 dictionary, extracted from the specification PDF (Part 2).",
    "# Made with: ste-lint extract",
    "# word\tpos\tapproved\tforms\talternatives\tnote",
    ...sorted,
    "",
  ].join("\n");
}

/** Reads the specification at `pdfPath` and writes the dictionary file to `outputPath`. */
export async function extractDictionary(pdfPath, outputPath, log = console.error) {
  const entries = await readEntries(pdfPath, log);
  const text = dictionaryText(entries);
  await writeFile(outputPath, text, "utf8");
  log(`rows: ${text.split("\n").length - 4}`);
  log(`wrote ${outputPath}`);
}

/**
 * The cache directory of ste-lint: STE_LINT_CACHE, else the cache directory
 * of the system.
 */
export function cacheDirectory(env = process.env, platform = process.platform) {
  if (env.STE_LINT_CACHE) return path.resolve(env.STE_LINT_CACHE);
  const home = os.homedir();
  if (platform === "win32") return path.join(env.LOCALAPPDATA ?? path.join(home, "AppData", "Local"), "ste-lint", "Cache");
  if (platform === "darwin") return path.join(home, "Library", "Caches", "ste-lint");
  return path.join(env.XDG_CACHE_HOME || path.join(home, ".cache"), "ste-lint");
}

const isPdf = (bytes) => bytes.subarray(0, 5).toString("latin1") === "%PDF-";

/**
 * Gives the path of the specification in the cache. When the cache does not
 * have it, or `refresh` is true, the function downloads it first.
 */
export async function downloadSpecification({ url = SPEC_URL, directory = cacheDirectory(), refresh = false, log = console.error } = {}) {
  const file = path.join(directory, "ASD-STE100_ISSUE9.pdf");
  if (!refresh) {
    const cached = await readFile(file).catch(() => null);
    if (cached && isPdf(cached)) {
      log(`using ${file}`);
      return file;
    }
  }
  const help = "Download the PDF yourself, then use: ste-lint extract <file.pdf>";
  log(`downloading ${url}`);
  let response;
  try {
    response = await fetch(url);
  } catch (error) {
    throw new Error(`cannot download ${url}: ${error.cause?.message ?? error.message}. ${help}`);
  }
  if (!response.ok) throw new Error(`cannot download ${url}: HTTP ${response.status}. ${help}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  if (!isPdf(bytes)) throw new Error(`${url} did not give a PDF file. ${help}`);
  // Write a temporary file, then rename it. Thus a stopped download does not
  // leave a partial PDF in the cache.
  await mkdir(directory, { recursive: true });
  const partial = `${file}.${process.pid}.part`;
  await writeFile(partial, bytes);
  await rename(partial, file);
  log(`saved ${file}`);
  return file;
}
