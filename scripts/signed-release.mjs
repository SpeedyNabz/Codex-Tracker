import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import {
  chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";

const version = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
const repo = "https://github.com/SpeedyNabz/Codex-Tracker";
const platforms = {
  win32: { id: "windows", target: "x86_64-pc-windows-msvc", bundles: ["nsis"],
    files: [["nsis", "_x64-setup.exe", ["windows-x86_64-nsis"]]] },
  darwin: { id: "macos", target: "universal-apple-darwin", bundles: ["app", "dmg"],
    files: [["dmg", ".dmg", []], ["macos", ".app.tar.gz", ["darwin-aarch64-app", "darwin-x86_64-app"]]] },
  linux: { id: "linux", target: "x86_64-unknown-linux-gnu", bundles: ["appimage", "deb"],
    files: [["appimage", ".AppImage", ["linux-x86_64-appimage"]], ["deb", ".deb", ["linux-x86_64-deb"]]] },
};

function run(command, args) {
  const result = spawnSync(command, args, { stdio: "inherit", windowsHide: true });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} exited with ${result.status}`);
}

function required(name) {
  const value = process.env[name]?.trim();
  if (!value) throw new Error(`Missing ${name}`);
  return value;
}

async function digest(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

async function build() {
  const platform = platforms[process.platform];
  if (!platform || (process.arch !== "x64" && process.platform !== "darwin")) {
    throw new Error("Run on a supported native release runner");
  }
  required("TAURI_SIGNING_PRIVATE_KEY");
  const demo = process.env.TRACKER_UPDATE_TEST_ORIGIN;
  const buildVersion = demo ? required("TRACKER_UPDATE_TEST_VERSION") : version;
  if (!/^\d+\.\d+\.\d+$/.test(buildVersion) || (demo && !/^http:\/\/127\.0\.0\.1:[1-9]\d{0,4}$/.test(demo))) {
    throw new Error("Staging builds require a numeric version and a loopback HTTP origin");
  }
  if (process.platform === "darwin" && !demo) {
    for (const name of ["APPLE_SIGNING_IDENTITY", "APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID"]) required(name);
  }
  const updater = {
    pubkey: required("TRACKER_UPDATER_PUBLIC_KEY"),
    endpoints: [demo ? `${demo}/latest.json` : `${repo}/releases/latest/download/latest.json`],
    requireSignedVersion: true,
    windows: { installMode: "passive" },
    ...(demo && { dangerousInsecureTransportProtocol: true }),
  };
  const config = {
    version: buildVersion,
    ...(demo && {
      productName: "Codex Tracker QA",
      identifier: "com.heavymask.codex-usage-overlay.qa",
    }),
    bundle: { createUpdaterArtifacts: true },
    plugins: {
      updater,
      ...(demo && { trackerUpdateTest: { origin: demo } }),
    },
  };
  const temp = mkdtempSync(join(tmpdir(), "tracker-release-"));
  try {
    const overlay = join(temp, "tauri.release.json");
    writeFileSync(overlay, JSON.stringify(config));
    run(process.execPath, [
      "node_modules/@tauri-apps/cli/tauri.js", "build", "--config", overlay,
      "--target", platform.target, "--bundles", platform.bundles.join(","), "--ci", "--", "--locked",
    ]);
    const base = resolve("src-tauri", "target", platform.target, "release", "bundle");
    const output = resolve("artifacts", demo ? "update-test" : "release", buildVersion, platform.id);
    mkdirSync(output, { recursive: true });
    const manifest = [];
    for (const [folder, suffix, targets] of platform.files) {
      const directory = join(base, folder);
      const candidates = readdirSync(directory).filter((name) =>
        name.endsWith(suffix) && (process.platform !== "win32" ||
          name.startsWith(demo ? "Codex Tracker QA_" : "Codex Tracker_")));
      const exact = candidates.filter((name) => name.includes(`_${buildVersion}_`));
      const matches = suffix === ".app.tar.gz" ? candidates : exact;
      if (matches.length !== 1) throw new Error(`Expected one ${suffix} for ${buildVersion} in ${directory}`);
      const source = join(directory, matches[0]);
      const name = matches[0].replaceAll(" ", ".");
      copyFileSync(source, join(output, name));
      if (suffix === ".AppImage") chmodSync(join(output, name), 0o755);
      if (targets.length) {
        const signature = readFileSync(`${source}.sig`, "utf8").trim();
        const comment = Buffer.from(signature, "base64").toString("utf8").split("\n")
          .find((line) => line.startsWith("trusted comment:"));
        if (!comment?.split("\t").includes(`version:${buildVersion}`)) {
          throw new Error(`Missing signed version on ${name}`);
        }
        writeFileSync(join(output, `${name}.sig`), signature + "\n");
      }
      manifest.push({ name, targets });
    }
    writeFileSync(join(output, "packages.json"), JSON.stringify(manifest));
    console.log(`Release assets staged in ${output}`);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

async function assemble(input, output, includeMac) {
  const entries = {};
  const names = new Set();
  mkdirSync(output, { recursive: true });
  for (const platform of Object.values(platforms)) {
    if (platform.id === "macos" && !includeMac) continue;
    const from = join(input, platform.id);
    const packages = JSON.parse(readFileSync(join(from, "packages.json"), "utf8"));
    const expectedTargets = platform.files.flatMap(([, , targets]) => targets);
    if (packages.length !== platform.files.length ||
        packages.flatMap((asset) => asset.targets).sort().join() !== expectedTargets.sort().join()) {
      throw new Error(`Incomplete package listing from ${platform.id}`);
    }
    for (const { name, targets } of packages) {
      if (!/^[\w.-]+$/.test(name) || names.has(name)) throw new Error(`Invalid or duplicate release asset ${name}`);
      const source = join(from, name);
      copyFileSync(source, join(output, name));
      names.add(name);
      if (targets.length) {
        const signature = readFileSync(`${source}.sig`, "utf8").trim();
        if (!signature) throw new Error(`Missing signature for ${name}`);
        copyFileSync(`${source}.sig`, join(output, `${name}.sig`));
        names.add(`${name}.sig`);
        for (const target of targets) {
          if (entries[target]) throw new Error(`Duplicate updater target ${target}`);
          entries[target] = { url: `${repo}/releases/download/v${version}/${name}`, signature };
        }
      }
    }
  }
  writeFileSync(join(output, "latest.json"), JSON.stringify({
    version, pub_date: new Date().toISOString(), platforms: entries,
  }, null, 2) + "\n");
  names.add("latest.json");
  const checksums = await Promise.all([...names].sort().map(async (name) =>
    `${await digest(join(output, name))}  ${name}`));
  writeFileSync(join(output, "SHA256SUMS.txt"), checksums.join("\n") + "\n");
}

const [command, input, output, includeMac] = process.argv.slice(2);
if (command === "build") await build();
else if (command === "assemble" && input && output && ["true", "false"].includes(includeMac)) {
  await assemble(input, output, includeMac === "true");
} else throw new Error("Use signed-release.mjs build or signed-release.mjs assemble <input> <output> <include-macos>");
