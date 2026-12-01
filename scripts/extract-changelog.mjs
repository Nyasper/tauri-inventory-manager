import { readFileSync } from "node:fs";

const tag = process.env.GITHUB_REF_NAME ?? process.argv[2] ?? "";
const version = tag.replace(/^v/, "");

if (!version) {
  console.error("Error: missing release tag/version.");
  process.exit(1);
}

const content = readFileSync("CHANGELOG.md", "utf8");
const lines = content.split(/\r?\n/);

const header = `## [${version}]`;
const semverHeader = `## [${version}.`;
let start = -1;

for (let i = 0; i < lines.length; i += 1) {
  if (lines[i].startsWith(header) || lines[i].startsWith(semverHeader)) {
    start = i;
    break;
  }
}

if (start === -1) {
  console.error(`Error: CHANGELOG.md does not contain a section for version "${version}".`);
  process.exit(1);
}

const body = [];
for (let i = start + 1; i < lines.length; i += 1) {
  if (/^## /.test(lines[i])) break;
  body.push(lines[i]);
}

const notes = body.join("\n").trim();
if (!notes) {
  console.error(`Error: CHANGELOG.md section for version "${version}" is empty.`);
  process.exit(1);
}

console.log(notes);
