#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const TOOLS_VERSION = "100.16.0";
const ROOT_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const BIN_DIR = path.join(ROOT_DIR, "src-tauri", "binaries");

const TARGET_ARCHIVES = {
  "aarch64-apple-darwin": {
    url: `https://fastdl.mongodb.org/tools/db/mongodb-database-tools-macos-arm64-${TOOLS_VERSION}.zip`,
    ext: "",
    type: "zip",
  },
  "x86_64-apple-darwin": {
    url: `https://fastdl.mongodb.org/tools/db/mongodb-database-tools-macos-x86_64-${TOOLS_VERSION}.zip`,
    ext: "",
    type: "zip",
  },
  "x86_64-unknown-linux-gnu": {
    url: `https://fastdl.mongodb.org/tools/db/mongodb-database-tools-ubuntu2204-x86_64-${TOOLS_VERSION}.tgz`,
    ext: "",
    type: "tgz",
  },
  "x86_64-pc-windows-msvc": {
    url: `https://fastdl.mongodb.org/tools/db/mongodb-database-tools-windows-x86_64-${TOOLS_VERSION}.zip`,
    ext: ".exe",
    type: "zip",
  },
};

function detectHostTarget() {
  const { platform, arch } = process;
  if (platform === "darwin") {
    return arch === "arm64" ? "aarch64-apple-darwin" : "x86_64-apple-darwin";
  }
  if (platform === "linux") {
    return "x86_64-unknown-linux-gnu";
  }
  if (platform === "win32") {
    return "x86_64-pc-windows-msvc";
  }
  throw new Error(`Unsupported host platform: ${platform}/${arch}`);
}

function findFileRecursive(dir, filename) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      const found = findFileRecursive(full, filename);
      if (found) return found;
    } else if (entry.name === filename) {
      return full;
    }
  }
  return null;
}

async function fetchUniversalMac(force) {
  const dumpUniversal = path.join(BIN_DIR, "mongodump-universal-apple-darwin");
  const restoreUniversal = path.join(BIN_DIR, "mongorestore-universal-apple-darwin");
  if (!force && fs.existsSync(dumpUniversal) && fs.existsSync(restoreUniversal)) {
    console.log("[prepare:tools] universal-apple-darwin: already present, skipping.");
    return;
  }

  await fetchTarget("x86_64-apple-darwin", force);
  await fetchTarget("aarch64-apple-darwin", force);

  for (const tool of ["mongodump", "mongorestore"]) {
    const x64Bin = path.join(BIN_DIR, `${tool}-x86_64-apple-darwin`);
    const armBin = path.join(BIN_DIR, `${tool}-aarch64-apple-darwin`);
    const outBin = path.join(BIN_DIR, `${tool}-universal-apple-darwin`);
    execFileSync("lipo", ["-create", x64Bin, armBin, "-output", outBin], {
      stdio: "inherit",
    });
    fs.chmodSync(outBin, 0o755);
  }
  console.log("[prepare:tools] Created universal-apple-darwin sidecars via lipo");
}

async function fetchTarget(target, force) {
  if (target === "universal-apple-darwin") {
    return fetchUniversalMac(force);
  }
  const spec = TARGET_ARCHIVES[target];
  if (!spec) {
    throw new Error(`Unsupported target triple: ${target}`);
  }

  fs.mkdirSync(BIN_DIR, { recursive: true });
  const dumpOut = path.join(BIN_DIR, `mongodump-${target}${spec.ext}`);
  const restoreOut = path.join(BIN_DIR, `mongorestore-${target}${spec.ext}`);

  if (!force && fs.existsSync(dumpOut) && fs.existsSync(restoreOut)) {
    console.log(`[prepare:tools] ${target}: already present, skipping.`);
    return;
  }

  console.log(`[prepare:tools] Downloading MongoDB Database Tools ${TOOLS_VERSION} for ${target}...`);
  const resp = await fetch(spec.url);
  if (!resp.ok) {
    throw new Error(`Failed to download ${spec.url}: HTTP ${resp.status}`);
  }

  const tmpDir = fs.mkdtempSync(path.join(BIN_DIR, "tmp-"));
  const archivePath = path.join(tmpDir, spec.type === "tgz" ? "tools.tgz" : "tools.zip");
  const extractDir = path.join(tmpDir, "extract");
  fs.mkdirSync(extractDir, { recursive: true });

  try {
    const buffer = Buffer.from(await resp.arrayBuffer());
    fs.writeFileSync(archivePath, buffer);

    if (spec.type === "tgz") {
      execFileSync("tar", ["-xzf", archivePath, "-C", extractDir], { stdio: "inherit" });
    } else if (process.platform === "win32") {
      try {
        execFileSync("tar", ["-xf", archivePath, "-C", extractDir], { stdio: "inherit" });
      } catch {
        execFileSync(
          "powershell",
          [
            "-NoProfile",
            "-Command",
            `Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::ExtractToDirectory('${archivePath.replace(/'/g, "''")}', '${extractDir.replace(/'/g, "''")}')`,
          ],
          { stdio: "inherit" }
        );
      }
    } else {
      execFileSync("unzip", ["-q", archivePath, "-d", extractDir], { stdio: "inherit" });
    }

    const dumpSrc = findFileRecursive(extractDir, `mongodump${spec.ext}`);
    const restoreSrc = findFileRecursive(extractDir, `mongorestore${spec.ext}`);
    if (!dumpSrc || !restoreSrc) {
      throw new Error(`Could not locate mongodump/mongorestore in archive for ${target}`);
    }

    fs.copyFileSync(dumpSrc, dumpOut);
    fs.copyFileSync(restoreSrc, restoreOut);
    if (process.platform !== "win32") {
      fs.chmodSync(dumpOut, 0o755);
      fs.chmodSync(restoreOut, 0o755);
    }
    console.log(`[prepare:tools] Installed sidecars for ${target}`);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

async function main() {
  const args = process.argv.slice(2);
  const force = args.includes("--force");
  const targetsArg = args.find((a) => a.startsWith("--targets="));
  const targets = targetsArg
    ? targetsArg
        .slice("--targets=".length)
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean)
    : [detectHostTarget()];

  for (const target of targets) {
    await fetchTarget(target, force);
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
