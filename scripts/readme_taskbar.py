"""Builds docs/screenshots/taskbar-popup.png and popup-open.gif from the offscreen popup renders.

Synthetic mockup: neutral gradient wallpaper, a Windows 11-style taskbar with SVG icons from assets/readme, the demo group button and
the real popup render (tests/out/readme_popup_*.png from the ignored readme_render_tests).
Run: cargo test readme_ -- --ignored; py scripts/readme_taskbar.py
"""
import shutil, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "screenshots"
W, H, BAR, SS = 680, 700, 96, 4          # canvas px, taskbar height (2x of 48 dip), supersampling
BTN = 88                                  # button pitch (2x of 44 dip)
FFMPEG = shutil.which("ffmpeg") or "ffmpeg"
FPS, SLIDE_MS, FADE_MS, SLIDE_PX = 30, 110, 140, 80   # [animation] window_slide_in_ms, content_translate_ms, 40 dip * 2


def wallpaper(dark):
    top, bottom = ((14, 22, 48), (60, 42, 96)) if dark else ((120, 170, 235), (214, 190, 235))
    img = Image.new("RGB", (W, H))
    d = ImageDraw.Draw(img)
    for y in range(H):
        t = y / (H - 1)
        d.line([(0, y), (W, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))
    return img


def rounded(size, radius):
    m = Image.new("L", (size[0] * SS, size[1] * SS), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, m.width - 1, m.height - 1], radius * SS, fill=255)
    return m.resize(size, Image.LANCZOS)


ICON_PX = 44                              # 22 dip icon at 2x
ICONS = ROOT / "assets" / "readme"


def svg_icon(name):
    """Render an SVG at 4x and downscale with LANCZOS for crisp edges."""
    import io, resvg_py
    big = Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_path=str(ICONS / f"{name}.svg"), width=ICON_PX * 4, height=ICON_PX * 4)))).convert("RGBA")
    return big.resize((ICON_PX, ICON_PX), Image.LANCZOS)


def taskbar(dark, group_icon):
    """Taskbar strip plus the x center of the group button."""
    bar = Image.new("RGBA", (W, BAR), (32, 32, 32, 235) if dark else (243, 243, 243, 235))
    d = ImageDraw.Draw(bar)
    d.line([(0, 0), (W, 0)], fill=(255, 255, 255, 30) if dark else (0, 0, 0, 25))
    first = W // 2 - 3 * BTN
    cy = BAR // 2
    place = lambda img, i: bar.alpha_composite(img, (first + i * BTN + (BTN - ICON_PX) // 2, cy - ICON_PX // 2))
    place(svg_icon("start"), 0)
    place(svg_icon("search"), 1)
    gx = first + 2 * BTN
    d.rounded_rectangle([gx + 4, 8, gx + BTN - 4, BAR - 8], 10, fill=(255, 255, 255, 28) if dark else (0, 0, 0, 22))
    place(group_icon.resize((ICON_PX, ICON_PX), Image.LANCZOS), 2)
    d.rounded_rectangle([gx + BTN // 2 - 8, BAR - 11, gx + BTN // 2 + 8, BAR - 8], 2, fill=(76, 160, 255, 255))
    for i, n in enumerate(("folder", "globe", "mail"), 3):
        place(svg_icon(n), i)
    return bar, gx + BTN // 2


def popup_layer(dark):
    pop = Image.open(ROOT / "tests" / "out" / f"readme_popup_{'dark' if dark else 'light'}.png").convert("RGBA")
    pop.putalpha(rounded(pop.size, 16))
    border = Image.new("RGBA", pop.size, (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle([0, 0, pop.width - 1, pop.height - 1], 16, outline=(255, 255, 255, 40) if dark else (0, 0, 0, 40))
    pop.alpha_composite(border)
    return pop


def compose(dark, pop, bar, cx, progress):
    """One frame: `progress` 0..1 slides and fades the popup in from the button."""
    img = wallpaper(dark).convert("RGBA")
    ease = 1 - (1 - progress) ** 3
    x, rest_y = cx - pop.width // 2, H - BAR - 24 - pop.height
    y = rest_y + round(SLIDE_PX * (1 - ease))
    shadow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([x, y + 6, x + pop.width, y + pop.height + 6], 16, fill=(0, 0, 0, round(110 * ease)))
    img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(14)))
    layer = pop.copy()
    layer.putalpha(layer.getchannel("A").point(lambda v: round(v * ease)))
    img.alpha_composite(layer, (x, y))
    img.alpha_composite(bar, (0, H - BAR))
    return img.convert("RGB")


def build_gif(dark, pop, bar, cx):
    frames = max(2, round(max(SLIDE_MS, FADE_MS) * FPS / 1000))
    seq = [0.0] * 6 + [i / frames for i in range(1, frames + 1)] + [1.0] * 48
    with tempfile.TemporaryDirectory() as tmp:
        for i, p in enumerate(seq):
            compose(dark, pop, bar, cx, p).resize((480, round(H * 480 / W)), Image.LANCZOS).save(Path(tmp) / f"f{i:03d}.png")
        pal, src = Path(tmp) / "pal.png", str(Path(tmp) / "f%03d.png")
        run = lambda *a: subprocess.run([FFMPEG, "-y", "-loglevel", "error", *a], check=True, creationflags=0x08000000)
        run("-framerate", str(FPS), "-i", src, "-vf", "palettegen=max_colors=128:stats_mode=diff", str(pal))
        run("-framerate", str(FPS), "-i", src, "-i", str(pal), "-lavfi", "paletteuse=dither=bayer:bayer_scale=4", "-loop", "0", str(OUT / "popup-open.gif"))


def main():
    dark = "--light" not in sys.argv
    icon = Image.open(ROOT / "tests" / "out" / "grid3.png").convert("RGBA")
    pop, (bar, cx) = popup_layer(dark), taskbar(dark, icon)
    compose(dark, pop, bar, cx, 1.0).save(OUT / "taskbar-popup.png")
    build_gif(dark, pop, bar, cx)


if __name__ == "__main__":
    main()
