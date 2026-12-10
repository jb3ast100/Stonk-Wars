// Runs the real game rules from play/index.html on the server, one sandbox per match.
// The game file is the single source of truth for cards and rules: the server loads its <script>
// into a Node vm with a do-nothing DOM, and drives the turn loop itself (both seats are people).
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const GAME_FILE = process.env.GAME_FILE || path.resolve(here, "../play/index.html");

const EXPORT = `window.__eng={get g(){return g},set g(v){g=v},S,PH,TK,CD,cost,targets,playCard,shortSell,beginTurn,endTurn,endRound,applyRoll,setPhase,checkWin,log,value,rnd,shuffle,expand,draw,ssDmg,capOf,quota,dcount,maxCopies,TYPES,DECKSIZE,live,rollNet:typeof rollNet==='function'?rollNet:null};`;

let compiled = null, compiledAt = 0;
function script() {
  const st = fs.statSync(GAME_FILE);
  if (compiled && st.mtimeMs === compiledAt) return compiled;
  const html = fs.readFileSync(GAME_FILE, "utf8");
  const blocks = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  let src = blocks.find((b) => b.includes("function playCard(") && b.includes("function beginTurn("));
  if (!src) throw new Error("engine: game script not found in " + GAME_FILE);
  const hook = "window.__sw=()=>g;";
  if (!src.includes(hook)) throw new Error("engine: export hook `window.__sw=()=>g;` missing from the game script");
  src = src.replace(hook, EXPORT + hook);
  compiled = new vm.Script(src, { filename: "stonk-wars-game.js" });
  compiledAt = st.mtimeMs;
  return compiled;
}

function fakeDom() {
  const el = new Proxy({}, {
    get(t, k) {
      if (k in t) return t[k];
      if (k === "style") return { setProperty() {} };
      if (k === "classList") return { add() {}, remove() {}, toggle() {}, contains: () => false };
      if (k === "dataset") return {};
      if (k === "querySelectorAll") return () => [];
      if (k === "querySelector" || k === "closest") return () => el;
      if (typeof k === "symbol") return undefined;
      return () => el;
    },
    set(t, k, v) { t[k] = v; return true; },
  });
  const store = new Map();
  return {
    el,
    document: { querySelector: () => el, querySelectorAll: () => [], addEventListener() {}, createElement: () => el, body: el },
    localStorage: { getItem: (k) => (store.has(k) ? store.get(k) : null), setItem: (k, v) => store.set(k, String(v)), removeItem: (k) => store.delete(k) },
  };
}

/** A fresh copy of the game rules. Returns the engine handle (window.__eng inside the sandbox). */
export function newEngine() {
  const dom = fakeDom();
  const ctx = {
    console, Math, Date, JSON, Promise, Object, Array, Set, Map, String, Number, Boolean, Error,
    setTimeout, clearTimeout,
    setInterval: () => 0, clearInterval() {}, // the page's UI timer; the server runs its own clocks
    requestAnimationFrame: () => 0,
    document: dom.document, localStorage: dom.localStorage, scrollTo() {}, addEventListener() {},
    navigator: { userAgent: "stonk-wars-server" }, location: { href: "", search: "", hash: "" },
  };
  ctx.window = ctx; ctx.globalThis = ctx; ctx.self = ctx;
  vm.createContext(ctx);
  script().runInContext(ctx, { timeout: 5000 });
  if (!ctx.__eng) throw new Error("engine: export failed");
  return ctx.__eng;
}

/** Card id <-> on-chain id mapping and the ticker/card lists, from a throwaway engine. */
export function catalogInfo() {
  const E = newEngine();
  return { tickers: E.TK.map((d) => d.id), cards: Object.keys(E.CD), S: { ...E.S } };
}
