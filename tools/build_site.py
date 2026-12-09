#!/usr/bin/env python3
"""Build the Stonk Wars website (index.html) from site/template.html.

Card data (art, tickers, action cards, rarities, phases) is copied straight out of
the game file, so the site always shows the same 100 cards as the game.
Run from the repo root after changing the game's cards or the site template:

    python3 tools/build_site.py
"""
import pathlib, sys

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
OUT.write_text(out, encoding="utf-8")
print(f"wrote {OUT.relative_to(ROOT)} ({len(out)//1024} KB)")
