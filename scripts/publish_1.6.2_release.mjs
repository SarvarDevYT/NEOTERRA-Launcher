import fs from "fs";
import path from "path";
import { execSync, spawn } from "child_process";

// 1. Get credentials from git
const cred = execSync("git credential fill", {
  input: "protocol=https\nhost=github.com\n",
  encoding: "utf-8"
});
const token = cred.match(/password=(.+)/)[1].trim();

const owner = "SarvarDevYT";
const repo = "NEOTERRA-Launcher";
const tagName = "v1.6.2";
const releaseName = "NeoTerra Launcher v1.6.2 (Cinematic Intro & Splash Screen)";
const body = `## 🚀 NeoTerra Minecraft Launcher v1.6.2 (Cinematic Intro & Splash Screen)

### 🎬 Yangi imkoniyatlar va qulayliklar:
- **🎭 Kinematik Splash Screen (AAA Intro ochilish)**: Dastur ochilishi bilanoq 0ms kechikish bilan markazda NeoTerra rasmiy emblemasi va orqasida zumrad/binafsha nafas oluvchi aura paydo bo'ladi.
- **🔊 Visual ovozi (Cinematic Intro Hit)**: Logotip to'liq namoyon bo'lishi bilan kuchli va mayin kinematik zarb tovushi (\`intro-hit.mp3\`) yangraydi.
- **🌊 Silliq erish (Smooth Blur & Crossfade)**: Fonda barcha 3D modellar, hisob va do'stlar tayyorlangach, intro silliq erib asosiy launcher ekrani ochiladi.
- **⚡ Tezkor o'tkazib yuborish (Skip)**: \`Escape\`, \`Space\`, \`Enter\` tugmalari yoki sichqoncha bilan bosilganda intro darhol o'tkazib yuboriladi va ovoz silliq pasayadi.
- **🛠️ Avvalgi tuzatishlar**: inPAY to'lov tizimi, balans sinxronizatsiyasi, do'stlik tizimi va multiplayer 3D kosmetika ko'rinishi to'liq o'z ichiga oladi.`;

async function getAssets(releaseId) {
  const res = await fetch(`https://api.github.com/repos/${owner}/${repo}/releases/${releaseId}/assets`, {
    headers: {
      Authorization: `Bearer ${token}`,
      "User-Agent": "NeoTerra-Release",
      Accept: "application/vnd.github.v3+json"
    }
  });
  if (res.ok) {
    return await res.json();
  }
  return [];
}

async function createOrGetRelease() {
  console.log(`Checking if release ${tagName} exists...`);
  const listRes = await fetch(`https://api.github.com/repos/${owner}/${repo}/releases`, {
    headers: {
      Authorization: `Bearer ${token}`,
      "User-Agent": "NeoTerra-Release",
      Accept: "application/vnd.github.v3+json"
    }
  });
  if (listRes.ok) {
    const list = await listRes.json();
    const found = list.find(r => r.tag_name === tagName);
    if (found) {
      console.log(`Release ${tagName} found (ID: ${found.id})`);
      return found;
    }
  }

  console.log(`Creating GitHub Release ${tagName}...`);
  const createRes = await fetch(`https://api.github.com/repos/${owner}/${repo}/releases`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${token}`,
      "User-Agent": "NeoTerra-Release",
      Accept: "application/vnd.github.v3+json",
      "Content-Type": "application/json"
    },
    body: JSON.stringify({
      tag_name: tagName,
      target_commitish: "main",
      name: releaseName,
      body: body,
      draft: false,
      prerelease: false
    })
  });

  if (!createRes.ok) {
    const errText = await createRes.text();
    throw new Error(`Failed to create release: ${errText}`);
  }
  const newRelease = await createRes.json();
  console.log(`SUCCESS: Created release ${tagName} (ID: ${newRelease.id})`);
  return newRelease;
}

async function deleteExistingAsset(assetId) {
  await fetch(`https://api.github.com/repos/${owner}/${repo}/releases/assets/${assetId}`, {
    method: "DELETE",
    headers: {
      Authorization: `Bearer ${token}`,
      "User-Agent": "NeoTerra-Release",
      Accept: "application/vnd.github.v3+json"
    }
  });
}

function uploadWithCurl(releaseId, fileName, filePath) {
  return new Promise((resolve, reject) => {
    console.log(`Uploading '${fileName}' via curl.exe (${fs.statSync(filePath).size} bytes)...`);
    const url = `https://uploads.github.com/repos/${owner}/${repo}/releases/${releaseId}/assets?name=${encodeURIComponent(fileName)}`;
    const proc = spawn("curl.exe", [
      "-s",
      "-X", "POST",
      "-H", `Authorization: Bearer ${token}`,
      "-H", "Content-Type: application/octet-stream",
      "-H", "User-Agent: NeoTerra-Release",
      "--data-binary", `@${filePath}`,
      url
    ]);

    let out = "";
    proc.stdout.on("data", (d) => { out += d.toString(); });
    proc.stderr.on("data", (d) => { out += d.toString(); });

    proc.on("close", (code) => {
      if (code === 0) {
        try {
          const json = JSON.parse(out);
          if (json.browser_download_url) {
            console.log(`SUCCESS: ${fileName} uploaded -> ${json.browser_download_url}`);
            resolve(json);
            return;
          }
          console.error(`Upload error response for ${fileName}:`, out);
          reject(new Error(out));
        } catch (e) {
          console.error(`Parse error for ${fileName}:`, out);
          reject(e);
        }
      } else {
        reject(new Error(`curl exited with code ${code}`));
      }
    });
  });
}

async function main() {
  const release = await createOrGetRelease();

  const files = [
    { name: "latest.yml", path: path.resolve("dist/latest.yml") },
    { name: "NeoTerraLauncher-Setup.exe", path: path.resolve("dist/NeoTerraLauncher-Setup.exe") },
    { name: "NeoTerra.Launcher.Setup.1.6.2.exe", path: path.resolve("dist/NeoTerra Launcher Setup 1.6.2.exe") },
    { name: "NeoTerra.Launcher.Setup.1.6.2.exe.blockmap", path: path.resolve("dist/NeoTerra Launcher Setup 1.6.2.exe.blockmap") }
  ];

  for (const item of files) {
    if (!fs.existsSync(item.path)) {
      console.warn(`File not found: ${item.path}`);
      continue;
    }
    const currentAssets = await getAssets(release.id);
    const itemSize = fs.statSync(item.path).size;
    const existing = currentAssets.find(a => a.name === item.name || a.name === item.name.replace(/\s+/g, '.'));
    if (existing) {
      if (existing.size === itemSize && (item.name !== 'latest.yml')) {
        console.log(`Skipping ${item.name} — already uploaded with exact size (${itemSize} bytes)`);
        continue;
      }
      console.log(`Deleting existing ${existing.name} (ID: ${existing.id}, size: ${existing.size} vs ${itemSize})...`);
      await deleteExistingAsset(existing.id);
      await new Promise(r => setTimeout(r, 1000));
    }
    await uploadWithCurl(release.id, item.name, item.path);
  }

  console.log("=== ALL GITHUB ASSETS UPLOADED FOR v1.6.2 ===");
}

main().catch(console.error);

