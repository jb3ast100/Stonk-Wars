#!/usr/bin/env python3
"""Build the Stonk Wars website (index.html) from site/template.html.

Card data (art, tickers, action cards, rarities, phases) is copied straight out of
the game file, so the site always shows the same 100 cards as the game.
Run from the repo root after changing the game's cards or the site template:

    python3 tools/build_site.py
"""
import hashlib, json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME = ROOT / "play" / "index.html"   # the game
TEMPLATE = ROOT / "site" / "template.html"
OUT = ROOT / "index.html"            # the website
GAME_URL = "play/"

game = GAME.read_text(encoding="utf-8")
start = game.index("const ART={")
end_marker = "const DECK="
end = game.index("\n", game.index(end_marker))
data = game[start:end]
for needed in ("const TK=", "const CD=", "const RAR=", "const ARTC=", "const PH=", "const DECK=", "function artSVG"):
    if needed not in data:
        sys.exit(f"build_site: could not find {needed!r} in the game's card data block")

tpl = TEMPLATE.read_text(encoding="utf-8")
out = tpl.replace("/*@@CARDDATA@@*/", "// ---- card data copied from play/index.html by tools/build_site.py ----\n" + data)
out = out.replace("__GAME_URL__", GAME_URL)
# on-chain card ids -> game card ids, and the fixed starter deck, from the contracts' catalog
catalog = json.loads((ROOT / "site" / "chain" / "catalog.json").read_text(encoding="utf-8"))
keys = [c["key"] for c in catalog["cards"]]
missing = [k for k in keys if f"id:'{k}'" not in data and f"'{k}':" not in data and f"{k}:" not in data]
if missing:
    sys.exit(f"build_site: catalog cards missing from the game: {missing}")
out = out.replace("__CID__", json.dumps(keys)).replace("__STARTER__", json.dumps(catalog["starter"]))
chain_js = ROOT / "chain.js"
if not chain_js.exists():
    sys.exit("build_site: chain.js is missing; build it with: cd site/chain && npm run build")
rpc = json.loads((ROOT / "site" / "chain" / "rpc.json").read_text(encoding="utf-8"))["devnet"]
out = out.replace("__RPC__", rpc)
out = out.replace("__CHAINV__", hashlib.sha256(chain_js.read_bytes()).hexdigest()[:10])
OUT.write_text(out, encoding="utf-8")
print(f"wrote {OUT.relative_to(ROOT)} ({len(out)//1024} KB)")
