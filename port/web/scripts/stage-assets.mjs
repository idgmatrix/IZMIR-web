import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const WEB_ROOT = path.resolve(__dirname, "..");
const IZMIR_ROOT = path.resolve(WEB_ROOT, "../..");
const OUT_DIR = path.join(WEB_ROOT, "dist", "assets");

const REQUIRED_ASSETS = [
  // Common files
  "IZMIR.BIN",
  "MIRINAE.BNK",
  "SYSPAL.INC",
  "PANNEL.INC",
  "SINTABLE.INC",
  "ENBAR.SPR",
  "ENBAR0.SPR",
  "SLDBAR.SPR",
  "SLDBAR0.SPR",
  "GAMMA11.DAT",
  "GAMMA12.DAT",
  "GAMMA13.DAT",
  "GAMMA14.DAT",
  "GAMMA15.DAT",
  "MENU.PCX",
  "MENUITEM.PCX",
  "HELPE.PCX",
  "HELP.PCX",
  // Stages 1..6
  ...[1, 2, 3, 4, 5, 6].flatMap((n) => [
    `TEXMAP${n}.BOD`,
    `BACK${n}.BOD`,
    `ST${n}.PAL`,
    `OBJECT${n}.BOD`,
    `ENMAP${n}.BOD`,
  ]),
  // Stage 7
  "ENDMAP.BOD",
  "BACK7.BOD",
  "END.PAL",
  "NAMEOBJ.BOD",
  "ENMAP7.BOD",
  // FLI animations (19)
  "MIRE.GRP",
  "MIR.GRP",
  "A1.GRP",
  "A2.GRP",
  "A3.GRP",
  "A4.GRP",
  "A5.GRP",
  "A6.GRP",
  "A7.GRP",
  "A8.GRP",
  "C01.GRP",
  "NEW1.GRP",
  "NEW2.GRP",
  "NEW3.GRP",
  "NEW4.GRP",
  "NEW5.GRP",
  "NEW6.GRP",
  "E1.GRP",
  "EXIT.GRP",
  // BGM (22)
  ...["PROL", "MENU", "OVER", "END", "STAF", "S1", "S2", "S3", "S4", "S5", "S6"].flatMap(
    (stem) => [`A-I-${stem}.MUE`, `S-I-${stem}.MUE`]
  ),
  // SFX (13)
  "IZBEAM1.MRV",
  "IZBOMB2.MRV",
  "IZ01.MRV",
  "IZ02.MRV",
  "IZ03.MRV",
  "IZ04.MRV",
  "IZ05.MRV",
  "IZ06.MRV",
  "IZ07.MRV",
  "IZ08.MRV",
  "IZ09.MRV",
  "IZ10.MRV",
  "IZ11.MRV",
];

const sourceIndex = new Map();
for (const entry of fs.readdirSync(IZMIR_ROOT, { withFileTypes: true })) {
  if (entry.isFile()) {
    sourceIndex.set(entry.name.toLowerCase(), path.join(IZMIR_ROOT, entry.name));
  }
}

fs.mkdirSync(OUT_DIR, { recursive: true });

let totalBytes = 0;
const missing = [];
for (const name of REQUIRED_ASSETS) {
  const src = sourceIndex.get(name.toLowerCase());
  if (!src) {
    missing.push(name);
    continue;
  }
  const dest = path.join(OUT_DIR, name);
  fs.copyFileSync(src, dest);
  totalBytes += fs.statSync(dest).size;
}

if (missing.length > 0) {
  console.error(`Missing ${missing.length} asset(s): ${missing.join(", ")}`);
  process.exit(1);
}

const totalMb = (totalBytes / (1024 * 1024)).toFixed(2);
console.log(`Staged ${REQUIRED_ASSETS.length} assets (${totalMb} MiB) into ${OUT_DIR}`);
