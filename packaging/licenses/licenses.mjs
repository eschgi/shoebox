// Writes LICENSES.txt, which ships beside Shoebox.exe: Shoebox's own license (the repository's LICENSE), then the
// open-source components the program holds and their licenses (docs/installation.md). The Rust crates come from cargo-about (about.toml beside this file: the licenses accepted and
// the target), the npm packages from what the UI's builds hold (ui/dist-packages, which `npm run build` writes) with
// their versions from package-lock.json and their own license files, and Inter, the UI's font, and the image model that
// finds look-alike photos (core/models), from the license beside each. A component without a license text, or under a license not accepted, fails the list.
//
//   node packaging/licenses/licenses.mjs --version 0.1.0 --output out/LICENSES.txt
//
// Without --output it prints the list.

import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");

/** What the UI's two builds hold of npm: the window's (app) and the phone's page (phone), as package folders. */
const bundledLists = ["app", "phone"].map((name) => join(root, "ui", "dist-packages", `${name}.json`));

/** The licenses accepted for npm packages; about.toml holds the Rust crates' list. */
const acceptedNpmLicenses = new Set(["0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "MIT"]);

/** Files the program ships that are under a license of their own. */
const assets = [
  {
    name: "Inter",
    version: "4.1",
    license: "OFL-1.1",
    address: "https://github.com/rsms/inter",
    licenseFile: join(root, "ui", "src", "assets", "fonts", "inter-LICENSE.txt"),
  },
  {
    name: "MediaPipe Image Embedder (MobileNet-V3 small)",
    version: "float32",
    license: "Apache-2.0",
    address: "https://ai.google.dev/edge/mediapipe/solutions/vision/image_embedder",
    licenseFile: join(root, "core", "models", "image-embedder-LICENSE.txt"),
  },
];

const licenseFileName = /^(licen[cs]e|copying|notice)([-._].*)?$/i;
const width = 120;
const rule = "-".repeat(width);

function main() {
  const { values } = parseArgs({ options: { version: { type: "string" }, output: { type: "string" } } });
  const version = values.version ?? /^version\s*=\s*"([^"]+)"/m.exec(readFileSync(join(root, "Cargo.toml"), "utf8"))?.[1];
  const own = readFileSync(join(root, "LICENSE"), "utf8").trim();
  const text = render(version, own, rustLicenses(), npmPackages(), assets.map(readAsset));
  if (values.output) {
    // A BOM and CRLF, as Notepad and every Windows editor expect.
    writeFileSync(values.output, "﻿" + text.replaceAll("\r\n", "\n").replaceAll("\n", "\r\n"), "utf8");
    console.log(`Wrote ${values.output}`);
  } else {
    process.stdout.write(text);
  }
}

/** cargo-about's list for app/Cargo.toml: each license text once, with the crates under it. */
function rustLicenses() {
  const manifest = join(root, "app", "Cargo.toml");
  // cargo-about reads every crate of the lockfile, those of other platforms too (Android's, macOS'), which a Windows
  // build never downloads: they are fetched first, so that cargo-about itself stays offline.
  execFileSync("cargo", ["fetch", "--locked", "--manifest-path", manifest], {
    cwd: root,
    stdio: ["ignore", "inherit", "inherit"],
  });
  // Written to a file: started from PowerShell (package.ps1), cargo-about refuses to print into a pipe.
  const folder = mkdtempSync(join(tmpdir(), "shoebox-licenses-"));
  const listed = join(folder, "about.json");
  let output;
  try {
    execFileSync(
      "cargo",
      [
        "about",
        "generate",
        "--format",
        "json",
        "--output-file",
        listed,
        "--config",
        join(here, "about.toml"),
        "--manifest-path",
        manifest,
        // The crates' own files and cargo-about's copy of the SPDX texts, never a web service: the same list every time.
        "--offline",
        "--locked",
        "--fail",
      ],
      { cwd: root, stdio: ["ignore", "inherit", "inherit"] },
    );
    output = readFileSync(listed, "utf8");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
  const about = JSON.parse(output);
  return about.licenses.map((license) => ({
    name: license.name,
    id: license.id,
    text: license.text,
    usedBy: license.used_by.map((use) => `${use.crate.name} ${use.crate.version}`).sort(compareText),
  }));
}

/** The npm packages the UI's builds hold, each with its license text. */
function npmPackages() {
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
  const packages = lock.packages;

  const found = new Map();
  for (const list of bundledLists) {
    if (!existsSync(list)) throw new Error(`${list} is missing: build the UI first (npm run build in ui/), which writes it`);
    for (const path of JSON.parse(readFileSync(list, "utf8"))) {
      const entry = packages[path];
      if (entry === undefined) throw new Error(`${path}, which a build of the UI holds, is not in package-lock.json`);
      found.set(path, entry);
    }
  }

  return [...found.entries()]
    .map(([path, entry]) => {
      const name = path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);
      const license = entry.license ?? "";
      if (!accepts(license)) throw new Error(`${name} ${entry.version} is under ${license || "no license"}, which is not accepted`);
      const folder = join(root, path);
      const files = existsSync(folder) ? readdirSync(folder).filter((file) => licenseFileName.test(file)).sort() : [];
      const text =
        files.length > 0 ? files.map((file) => readFileSync(join(folder, file), "utf8").trim()).join("\n\n") : readmeLicense(folder);
      if (!text) throw new Error(`${name} ${entry.version} has no license file in ${folder}, nor its text in its README`);
      return { name, version: entry.version, license, text };
    })
    .sort((a, b) => compareText(a.name, b.name));
}

/**
 * The license section of a package's README, for a package that ships no license file (mime-match, wildcard): the
 * section under a heading *License* or *License(s)*, when it holds a whole text and not a mere mention.
 */
function readmeLicense(folder) {
  const readme = existsSync(folder) ? readdirSync(folder).find((file) => /^readme(\.md|\.markdown)?$/i.test(file)) : undefined;
  if (!readme) return null;
  const text = readFileSync(join(folder, readme), "utf8");
  const heading = /^(#{1,6})\s*licen[cs]es?(\(s\))?\s*$/im.exec(text);
  if (!heading) return null;
  const rest = text.slice(heading.index + heading[0].length);
  const end = rest.search(new RegExp(`^#{1,${heading[1].length}}\\s`, "m"));
  const section = (end === -1 ? rest : rest.slice(0, end)).trim();
  return section.length >= 200 ? section : null;
}

/** Whether an SPDX expression is satisfied by the accepted licenses: one of an OR, all of an AND. */
function accepts(expression) {
  const terms = expression.replaceAll("(", " ").replaceAll(")", " ").trim();
  if (terms.length === 0) return false;
  return terms.split(/\s+OR\s+/).some((alternative) => alternative.split(/\s+AND\s+/).every((id) => acceptedNpmLicenses.has(id.trim())));
}

function readAsset(asset) {
  return { ...asset, text: readFileSync(asset.licenseFile, "utf8").trim() };
}

function render(version, own, rust, npm, files) {
  const lines = [];
  const heading = (title) => lines.push("", title, "=".repeat(title.length), "");
  lines.push(`Shoebox ${version}: its license, and the open-source components it ships with theirs`);
  lines.push("");
  lines.push(...wrap("Shoebox is under the MIT License, whose text follows. Shoebox.exe also holds the open-source components listed after it: the Rust crates of the program, the npm packages of its window, the font it writes with and the image model it compares photos with. Each license names the components it covers, and its text follows."));

  heading("Shoebox");
  lines.push(own);

  heading("Rust crates");
  for (const license of rust) {
    lines.push(rule, `${license.name} (${license.id})`, ...wrap(`Used by: ${license.usedBy.join(", ")}`), rule, "", license.text.trim(), "");
  }

  heading("npm packages");
  for (const item of npm) {
    lines.push(rule, `${item.name} ${item.version} (${item.license})`, rule, "", item.text, "");
  }

  heading("Font and image model");
  for (const file of files) {
    lines.push(rule, `${file.name} ${file.version} (${file.license}), ${file.address}`, rule, "", file.text, "");
  }
  return lines.join("\n").replaceAll(/[ \t]+$/gm, "") + "\n";
}

/** Breaks a paragraph into lines of at most `width` characters, at spaces. */
function wrap(text) {
  const lines = [];
  let line = "";
  for (const word of text.split(/\s+/)) {
    if (line.length > 0 && line.length + 1 + word.length > width) {
      lines.push(line);
      line = word;
    } else {
      line = line.length > 0 ? `${line} ${word}` : word;
    }
  }
  if (line.length > 0) lines.push(line);
  return lines;
}

function compareText(a, b) {
  return a.localeCompare(b, "en");
}

main();
