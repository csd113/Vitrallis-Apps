# Artwork

`icon.svg` is original Vitrallis SSH artwork. The 128×128 App Center and
launcher file `../icon.png` places the mark on a genuine transparent canvas.
The 4-bit glyph masks are raster subsets of DejaVu Sans, DejaVu Sans Bold and
DejaVu Sans Mono. The fonts are not installed or loaded at runtime. Their
license is in [FONT-LICENSE.txt](FONT-LICENSE.txt).

Use `tests/artwork.py` on Debian 12 with `python3-pil`,
`fonts-dejavu-core`, and `librsvg2-bin` to rebuild the masks and PNG.
