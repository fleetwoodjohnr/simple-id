// Validate versions and collect only explicitly requested desktop packages.
import { readFileSync, copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";
const json = (file) => JSON.parse(readFileSync(file, "utf8"));
const version = json("package.json").version;
const tag = process.env.RELEASE_TAG || "v" + version;
const versions = [
  json("package-lock.json").version,
  json("src-tauri/tauri.conf.json").version,
  readFileSync("Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)?.[1],
];
if (
  !/^v\d+\.\d+\.\d+$/.test(tag) ||
  tag !== "v" + version ||
  versions.some((v) => v !== version)
)
  throw Error("Release tag and app versions must match");
const [root, platform, formats] = process.argv.slice(2);
if (root) {
  const extensions = {
    appimage: ".AppImage",
    deb: ".deb",
    rpm: ".rpm",
    nsis: "-setup.exe",
    msi: ".msi",
    dmg: ".dmg",
  };
  mkdirSync("out", { recursive: true });
  for (const format of formats.split(",")) {
    const ext = extensions[format];
    const folder = join(root, "bundle", format);
    const files = readdirSync(folder, { withFileTypes: true }).filter(
      (f) => f.isFile() && f.name.endsWith(ext),
    );
    if (!ext || files.length !== 1)
      throw Error("Expected exactly one " + format + " installer in " + folder);
    copyFileSync(
      join(folder, files[0].name),
      join("out", "Simple-ID_" + version + "_" + platform + ext),
    );
  }
}
