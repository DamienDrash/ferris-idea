#!/usr/bin/env python3
"""README banner of Ferris IDEA, dark and light (2026-12-01), called by scripts/brand-assets.py.

Layout after the image the project owner chose on 2026-12-01: the tagline left, the crab of the
brand grid right over a schematic editor frame, the wordmark bottom left. Crab, cursor and wordmark
come from scripts/brand-assets.py (same grid, same paths); the text is outlined from Inter 4.1 Bold
(Display optical size) and JetBrains Mono 2.304 Regular, both SIL OFL 1.1, so the SVG needs no font
on the viewer's machine.

Writes ferris-idea-banner.svg and ferris-idea-banner-light.svg. Needs uharfbuzz and fontTools
(tested with uharfbuzz 0.51.7 and fontTools 4.60.2) and the two font files; how to get the pinned
fonts is in docs/design/BRAND_GUIDELINES.md, section 4 ("Repository banner").
"""
import os

WIDTH, HEIGHT = 1280, 400


class Face:
    def __init__(self, path):
        import uharfbuzz as hb
        from fontTools.ttLib import TTFont
        self.hb_mod = hb
        self.tt = TTFont(path)
        self.gs = self.tt.getGlyphSet()
        self.order = self.tt.getGlyphOrder()
        self.upem = self.tt["head"].unitsPerEm
        self.hb = hb.Font(hb.Face(hb.Blob.from_file_path(path)))

    def path(self, text, x, baseline, size):
        """SVG path data of `text` shaped by HarfBuzz (kerning, ligatures off) at `size` px."""
        from fontTools.pens.svgPathPen import SVGPathPen
        from fontTools.pens.transformPen import TransformPen
        hb = self.hb_mod
        buf = hb.Buffer(); buf.add_str(text); buf.guess_segment_properties()
        hb.shape(self.hb, buf, {"liga": False, "calt": False})
        k = size / self.upem
        pen = SVGPathPen(self.gs)
        pen_x = 0
        for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
            name = self.order[info.codepoint]
            gx = x + (pen_x + pos.x_offset) * k
            gy = baseline - pos.y_offset * k
            self.gs[name].draw(TransformPen(pen, (k, 0, 0, -k, gx, gy)))
            pen_x += pos.x_advance
        return pen.getCommands(), pen_x * k


def write_banners(out, crab, wordmark, cols, rows, inter_ttf, mono_ttf):
    """Writes both banners into `out`; `crab`, `wordmark`, `cols` and `rows` from brand-assets.py."""
    inter, mono = Face(inter_ttf), Face(mono_ttf)
    Wd, Ht = WIDTH, HEIGHT

    def banner(bg, grid, fg, sub, acc, frame, crab_fg, crab_acc, word_fg, word_acc):
        g = "".join(f'<path d="M{x} 0V{Ht}"/>' for x in range(0, Wd + 1, 40)) + \
            "".join(f'<path d="M0 {y}H{Wd}"/>' for y in range(0, Ht + 1, 40))
        parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {Wd} {Ht}" width="{Wd}" height="{Ht}" role="img" '
                 f'aria-label="Ferris IDEA. Your IDE. Your database. Your model. Rust-native IDE, built-in SQL client, bring your own AI.">',
                 f'<rect width="{Wd}" height="{Ht}" fill="{bg}"/>',
                 f'<g stroke="{grid}" stroke-opacity="0.35" stroke-width="1">{g}</g>']
        # Schematic editor frame (no real UI, no readable code).
        fx, fy, fw, fh = 846, 48, 376, 214
        u = 11; ox = 700; oy = 320 - rows * u
        # The frame stands behind the crab: hidden where the crab's box is (as in the chosen image).
        parts.append(f'<defs><mask id="behind"><rect width="{Wd}" height="{Ht}" fill="#fff"/>'
                     f'<rect x="{ox - 6}" y="{oy - 6}" width="{cols*u + 12}" height="{Ht}" fill="#000"/></mask></defs>')
        parts.append('<g mask="url(#behind)">')
        parts.append(f'<g fill="none" stroke="{frame}" stroke-width="3"><rect x="{fx}" y="{fy}" width="{fw}" height="{fh}" rx="14"/>'
                     f'<path d="M{fx} {fy+40}H{fx+fw}"/>'
                     + "".join(f'<circle cx="{fx+26+i*28}" cy="{fy+20}" r="7"/>' for i in range(3)) + '</g>')
        parts.append(f'<g fill="{frame}">' + "".join(
            f'<rect x="{fx+182}" y="{fy+66+i*30}" width="{w}" height="10" rx="5"/>' for i, w in enumerate((164, 96, 152, 104))) + '</g></g>')
        # The crab, 11 px per cell, bottom on the grid line y = 320.
        parts.append(crab(ox, oy, u, crab_fg, crab_acc))
        # Tagline, three lines; the third in the accent.
        for i, (line, col) in enumerate((("Your IDE.", fg), ("Your database.", fg), ("Your model.", acc))):
            d, _ = inter.path(line, 62, 112 + i * 70, 62)
            parts.append(f'<path d="{d}" fill="{col}"/>')
        d, _ = mono.path("Rust-native IDE · built-in SQL client · bring your own AI", 64, 298, 16)
        parts.append(f'<path d="{d}" fill="{sub}"/>')
        parts.append(wordmark(64, 352, 18, word_fg, word_acc))
        parts.append('</svg>')
        return "".join(parts)

    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "ferris-idea-banner.svg"), "w") as f:
        f.write(banner("#2E3440", "#4C566A", "#ECEFF4", "#D8DEE9", "#88C0D0", "#4C566A",
                       "#ECEFF4", "#88C0D0", "#ECEFF4", "#88C0D0") + "\n")
    with open(os.path.join(out, "ferris-idea-banner-light.svg"), "w") as f:
        f.write(banner("#ECEFF4", "#D8DEE9", "#2E3440", "#4C566A", "#4C6A91", "#B8C1D1",
                       "#2E3440", "#5E81AC", "#2E3440", "#4C6A91") + "\n")
