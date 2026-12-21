"""Builds docs/screenshots/taskbar-popup.png and popup-open.gif from the offscreen popup renders.

Synthetic mockup: neutral gradient wallpaper, a drawn Windows 11-style taskbar, the demo group button and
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


def start_icon(d, cx, cy, color):
    for dx in (-1, 0):
        for dy in (-1, 0):
            x, y = cx + dx * 14 + (2 if dx == 0 else -1), cy + dy * 14 + (2 if dy == 0 else -1)
            d.rectangle([x - 1 if dx == 0 else x - 12, y - 1 if dy == 0 else y - 12, x + 11 if dx == 0 else x, y + 11 if dy == 0 else y], fill=color)


def taskbar(dark, group_icon):
    """Taskbar strip plus the x center of the group button."""
    bar = Image.new("RGBA", (W, BAR), (32, 32, 32, 235) if dark else (243, 243, 243, 235))
    d = ImageDraw.Draw(bar)
    d.line([(0, 0), (W, 0)], fill=(255, 255, 255, 30) if dark else (0, 0, 0, 25))
    first = W // 2 - 2 * BTN - BTN // 2 + 0
    cy, fg = BAR // 2, (255, 255, 255) if dark else (30, 30, 30)
    start_icon(d, first + BTN // 2, cy, (76, 160, 255))
    d.ellipse([first + BTN + 28, cy - 18, first + BTN + 52, cy + 6], outline=fg, width=3)
    d.line([(first + BTN + 49, cy + 3), (first + BTN + 60, cy + 14)], fill=fg, width=3)
    gx = first + 2 * BTN
    d.rounded_rectangle([gx + 4, 8, gx + BTN - 4, BAR - 8], 8, fill=(255, 255, 255, 28) if dark else (0, 0, 0, 22))
    icon = group_icon.resize((44, 44), Image.LANCZOS)
    bar.alpha_composite(icon, (gx + BTN // 2 - 22, cy - 22))
    d.rounded_rectangle([gx + BTN // 2 - 8, BAR - 11, gx + BTN // 2 + 8, BAR - 8], 2, fill=(76, 160, 255, 255))
    d.rounded_rectangle([first + 3 * BTN + 24, cy - 18, first + 3 * BTN + 64, cy + 18], 8, fill=(255, 185, 60, 255))
    d.ellipse([first + 4 * BTN + 24, cy - 18, first + 4 * BTN + 64, cy + 18], fill=(70, 190, 130, 255))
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


main()
