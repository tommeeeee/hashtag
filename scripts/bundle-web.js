node -e '
const fs = require("fs");
const ts = require("./mobile/node_modules/typescript");

const bundlePath = "./mobile/dist/_expo/static/js/web/index-bd5116ab86187e90a2b6902b4d4e3201.js";
const backupPath = "./mobile/dist/_expo/static/js/web/vendor-base.js";
const raw = fs.readFileSync(backupPath, "utf8");
const base = raw.replace(/__r\(3\);\s*__r\(0\);\s*$/, "");

function compileMod(filePath, modId) {
  const src = fs.readFileSync(filePath, "utf8");
  const out = ts.transpileModule(src, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2020,
      jsx: ts.JsxEmit.ReactJSX,
      esModuleInterop: true,
    },
    fileName: filePath,
  });
  return `
__d(function(g,r,i,a,m,e,d){
  "use strict";
  const _rn = {
    get SafeAreaView() { return (r(141).default || r(141)); },
    get View() { return (r(142).default || r(142)); },
    get ScrollView() { return (r(172).default || r(172)); },
    get Text() { return (r(179).default || r(179)); },
    get TextInput() { return (r(180).default || r(180)); },
    get Pressable() { return (r(181).default || r(181)); },
    get StyleSheet() { return (r(44).default || r(44)); },
    get ActivityIndicator() { return (r(188).default || r(188)); },
    get Platform() { return (r(96).default || r(96)); }
  };
  function require(id) {
    if (id === "react") { const R = r(36); return R.default ? Object.assign({}, R, { default: R.default }) : Object.assign({ default: R }, R); }
    if (id === "react/jsx-runtime") return r(192);
    if (id === "react-native") return _rn;
    if (id.endsWith("/lib/api")) return r(189);
    if (id.endsWith("/lib/theme")) return r(190);
    if (id.endsWith("/InteractiveEditorialStage")) return r(196);
    if (id.endsWith("/ProfileScreen")) return r(191);
    if (id.endsWith("/DiscoverScreen")) return r(194);
    if (id.endsWith("/SocialScreen")) return r(195);
    throw new Error("Unknown require: " + id);
  }
  var exports = e;
  var module = m;
  ${out.outputText}
},${modId},[]);`;
}

let cleaned = base;
for (const id of [140, 189, 190, 191, 194, 195]) {
  cleaned = cleaned.replace(new RegExp(`\\},\\s*${id},\\s*\\[[0-9,\\s]*\\]\\);`, "g"), `},${id + 9000},[]);`);
}

const patches = [
  compileMod("./mobile/src/lib/api.ts", 189),
  compileMod("./mobile/src/lib/theme.ts", 190),
  compileMod("./mobile/src/components/InteractiveEditorialStage.tsx", 196),
  compileMod("./mobile/src/screens/ProfileScreen.tsx", 191),
  compileMod("./mobile/src/screens/DiscoverScreen.tsx", 194),
  compileMod("./mobile/src/screens/SocialScreen.tsx", 195),
  compileMod("./mobile/App.tsx", 140),
].join("\n");

const finalBundle = cleaned + "\n" + patches + "\n__r(3);\n__r(0);\n";
fs.writeFileSync(bundlePath, finalBundle, "utf8");
console.log("Rebuilt cleanly!");
' && node -e '
const { chromium } = require("playwright");
  const fs = require("fs"), nodePath = require("path");
  fs.mkdirSync(nodePath.resolve(process.cwd(), "artifacts"), { recursive: true });
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  const errors = [];
  page.on("pageerror", err => errors.push(err.message));
  await page.goto("http://localhost:8081", { waitUntil: "networkidle", timeout: 10000 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: nodePath.resolve(process.cwd(), "artifacts/preview-mobile.png"), fullPage: true });
  await page.setViewportSize({ width: 920, height: 980 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: nodePath.resolve(process.cwd(), "artifacts/preview-desktop.png"), fullPage: true });
  console.log("Screenshots captured! Page errors:", errors);
  await browser.close();
})();
'