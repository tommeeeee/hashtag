const fs = require("fs");
const path = require("path");
const ts = require(path.resolve(__dirname, "../mobile/node_modules/typescript"));

const bundlePath = "./mobile/dist/_expo/static/js/web/index-2758074cf4b12dcb11beeb672d1c1adf.js";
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
    get Platform() { return (r(96).default || r(96)); },
    useWindowDimensions() {
      const w = typeof window !== "undefined" && window.innerWidth ? window.innerWidth : 900;
      const h = typeof window !== "undefined" && window.innerHeight ? window.innerHeight : 800;
      return { width: w, height: h, scale: 1, fontScale: 1 };
    }
  };
  function require(id) {
    if (id === "react") { const R = r(36); return R.default ? Object.assign({}, R, { default: R.default }) : Object.assign({ default: R }, R); }
    if (id === "react/jsx-runtime") return r(192);
    if (id === "react-native") return _rn;
    if (id.endsWith("/lib/api") || id === "./api" || id === "../lib/api") return r(189);
    if (id.endsWith("/lib/theme") || id === "./theme" || id === "../lib/theme") return r(190);
    if (id.endsWith("/lib/persona") || id === "./persona" || id === "./lib/persona" || id === "../lib/persona") return r(197);
    if (id.endsWith("/PhotoGallery") || id === "./PhotoGallery" || id === "../components/PhotoGallery") return r(206);
    if (id.endsWith("/PersonaMatchCard") || id === "./PersonaMatchCard" || id === "../components/PersonaMatchCard") return r(205);
    if (id.endsWith("/InteractiveEditorialStage")) return r(196);
    if (id.endsWith("/ProfileScreen")) return r(191);
    if (id.endsWith("/DiscoverScreen")) return r(194);
    if (id.endsWith("/SocialScreen")) return r(195);
    if (id.endsWith("/PersonaScreen") || id === "./PersonaScreen" || id === "./src/screens/PersonaScreen") return r(198);
    if (id.endsWith("/PersonaMatchesScreen") || id === "./PersonaMatchesScreen" || id === "./src/screens/PersonaMatchesScreen") return r(199);
    throw new Error("Unknown require: " + id);
  }
  var exports = e;
  var module = m;
  ${out.outputText}
},${modId},[]);`;
}

let cleaned = base;
for (const id of [140, 189, 190, 191, 194, 195, 197, 198, 199]) {
  cleaned = cleaned.replace(new RegExp(`\\},\\s*${id},\\s*\\[[0-9,\\s]*\\]\\);`, "g"), `},${id + 9000},[]);`);
}

const patches = [
  compileMod("./mobile/src/lib/api.ts", 189),
  compileMod("./mobile/src/lib/theme.ts", 190),
  compileMod("./mobile/src/lib/persona.ts", 197),
  compileMod("./mobile/src/components/PhotoGallery.tsx", 206),
  compileMod("./mobile/src/components/PersonaMatchCard.tsx", 205),
  compileMod("./mobile/src/screens/PersonaScreen.tsx", 198),
  compileMod("./mobile/src/screens/PersonaMatchesScreen.tsx", 199),
  compileMod("./mobile/src/screens/SocialScreen.tsx", 195),
  compileMod("./mobile/App.tsx", 140),
].join("\n");

const finalBundle = cleaned + "\n" + patches + "\n__r(3);\n__r(0);\n";
fs.writeFileSync(bundlePath, finalBundle, "utf8");
console.log("Successfully rebuilt persona bundle to", bundlePath);
