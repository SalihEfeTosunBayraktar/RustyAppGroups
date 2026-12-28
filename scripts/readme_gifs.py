"""Builds docs/screenshots/file-drop.gif, search.gif, running-apps.png and the shortcut/update stills.

The popup pictures are drawn by the app itself (src/popup/readme_gif_tests.rs and the render tests);
the desktop, taskbar, cursor, dragged file and key caps around them are synthetic.
Run: cargo test -- --ignored readme_gif; cargo test; py scripts/readme_gifs.py
"""
import subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

from readme_taskbar import BAR, FFMPEG, H, OUT, ROOT, SS, W, rounded, taskbar, wallpaper

FPS, WIDTH = 25, 480
RENDERS = ROOT / "tests" / "out"
FONT = "C:/Windows/Fonts/segoeui.ttf"


def card(image):
    """A popup render with its rounded corners and border."""
    pop = image.convert("RGBA")
    pop.putalpha(rounded(pop.size, 16))
    border = Image.new("RGBA", pop.size, (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle([0, 0, pop.width - 1, pop.height - 1], 16, outline=(255, 255, 255, 40))
    pop.alpha_composite(border)
    return pop


def ease(t):
    return t * t * (3 - 2 * t)


class Scene:
    def __init__(self):
        self.bar, self.cx = taskbar(True, Image.open(RENDERS / "grid3.png").convert("RGBA"))
        self.back = wallpaper(True).convert("RGBA")

    def origin(self, pop):
        return self.cx - pop.width // 2, H - BAR - 24 - pop.height

    def draw(self, pop=None, shown=1.0, under=None):
        """`shown` 0..1 slides and fades the popup; `under` draws on the desktop below it."""
        img = self.back.copy()
        if under:
            under(img)
        if pop is not None and shown > 0:
            x, y = self.origin(pop)
            y += round(80 * (1 - shown))
            shadow = Image.new("RGBA", img.size, (0, 0, 0, 0))
            ImageDraw.Draw(shadow).rounded_rectangle([x, y + 6, x + pop.width, y + pop.height + 6], 16, fill=(0, 0, 0, round(110 * shown)))
            img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(14)))
            layer = pop.copy()
            layer.putalpha(layer.getchannel("A").point(lambda v: round(v * shown)))
            img.alpha_composite(layer, (x, y))
        img.alpha_composite(self.bar, (0, H - BAR))
        return img


def photo(size):
    """The dragged picture: a small landscape."""
    w, h = size
    img = Image.new("RGBA", (w * SS, h * SS), (135, 190, 240, 255))
    d = ImageDraw.Draw(img)
    s = lambda pts: [(x * w * SS, y * h * SS) for x, y in pts]
    d.ellipse(s([(0.62, 0.12), (0.84, 0.40)]), fill=(255, 214, 90, 255))
    d.polygon(s([(0, 1), (0.36, 0.42), (0.70, 1)]), fill=(52, 120, 92, 255))
    d.polygon(s([(0.36, 1), (0.70, 0.56), (1, 1)]), fill=(78, 150, 108, 255))
    img = img.resize(size, Image.LANCZOS)
    frame = Image.new("RGBA", (w + 8, h + 8), (255, 255, 255, 255))
    frame.alpha_composite(img, (4, 4))
    return frame


def cursor():
    pts = [(0, 0), (0, 34), (8, 27), (14, 40), (20, 37), (14, 25), (25, 25)]
    img = Image.new("RGBA", (30 * SS, 44 * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    big = [((x + 1) * SS, (y + 1) * SS) for x, y in pts]
    d.polygon(big, fill=(255, 255, 255, 255))
    d.line(big + big[:1], fill=(20, 20, 20, 255), width=2 * SS, joint="curve")
    return img.resize((30, 44), Image.LANCZOS)


def label(img, text, center, y, size=22):
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, size)
    x = center - d.textlength(text, font=font) / 2
    d.text((x + 1, y + 1), text, font=font, fill=(0, 0, 0, 160))
    d.text((x, y), text, font=font, fill=(255, 255, 255, 255))


def write_gif(frames, name, colors=128):
    """`frames`: (image, milliseconds)."""
    with tempfile.TemporaryDirectory() as tmp:
        count, clock = 0, 0.0
        for image, ms in frames:
            clock += ms
            small = None
            while count * 1000 / FPS < clock:
                small = small or image.convert("RGB").resize((WIDTH, round(H * WIDTH / W)), Image.LANCZOS)
                small.save(Path(tmp) / f"f{count:04d}.png", compress_level=1)
                count += 1
        pal, src = str(Path(tmp) / "pal.png"), str(Path(tmp) / "f%04d.png")
        run = lambda *a: subprocess.run([FFMPEG, "-y", "-loglevel", "error", *a], check=True, creationflags=0x08000000)
        run("-framerate", str(FPS), "-i", src, "-vf", f"palettegen=max_colors={colors}:stats_mode=diff", pal)
        run("-framerate", str(FPS), "-i", src, "-i", pal, "-lavfi", "paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", "-loop", "0", str(OUT / name))


def icon_of(pop, cell):
    """The item's icon as the popup drew it: the square between the cell's top and its title, on transparent."""
    l, t, r = cell
    side = 34
    x, y = round((l + r) / 2 - side / 2), round(t + 22)
    icon = pop.crop((x, y, x + side, y + side)).convert("RGBA")
    back = Image.new("RGB", icon.size, icon.getpixel((0, 0))[:3])
    differs = ImageChops.difference(icon.convert("RGB"), back).convert("L")
    icon.putalpha(differs.point(lambda v: min(255, v * 6)))
    return icon


def app_window(icon, title, size=(520, 400)):
    """The window of the app that opened the file, drawn plainly; the README calls these pictures illustrations."""
    w, h = size
    img = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, w - 1, h - 1], 16, fill=(243, 243, 243, 255), outline=(120, 120, 130, 255), width=2)
    img.alpha_composite(icon.resize((32, 32), Image.LANCZOS), (20, 14))
    d.text((64, 30), title, font=ImageFont.truetype(FONT, 24), fill=(30, 30, 30, 255), anchor="lm")
    for i, x in enumerate((w - 160, w - 100, w - 40)):
        if i == 0:
            d.line([x - 9, 30, x + 9, 30], fill=(60, 60, 60, 255), width=2)
        elif i == 1:
            d.rectangle([x - 8, 22, x + 8, 38], outline=(60, 60, 60, 255), width=2)
        else:
            d.line([x - 8, 22, x + 8, 38], fill=(60, 60, 60, 255), width=2)
            d.line([x - 8, 38, x + 8, 22], fill=(60, 60, 60, 255), width=2)
    d.rectangle([2, 60, w - 3, h - 16], fill=(214, 219, 228, 255))
    opened = photo((w - 170, h - 130))
    img.alpha_composite(opened, ((w - opened.width) // 2, 60 + (h - 78 - opened.height) // 2))
    return img


def drop_gif(scene):
    folder = RENDERS / "gif_drop"
    pops = {p.stem: card(Image.open(p)) for p in folder.glob("*.png")}
    cells = [tuple(float(v) for v in line.split()) for line in (folder / "cells.txt").read_text().split("\n") if line]
    rest = pops["rest"]
    left, top = scene.origin(rest)
    picture, pointer = photo((76, 56)), cursor()
    home = (W - 110, 70)
    grab = (home[0] + 46, home[1] + 36)
    middle = lambda i: (left + round((cells[i][0] + cells[i][2]) / 2) + 6, top + round((cells[i][1] + cells[i][3]) / 2) - 4)

    def inside(pt):
        return left <= pt[0] < left + rest.width and top <= pt[1] < top + rest.height

    def state(pt):
        if not inside(pt):
            return rest
        for i, (l, t, r, b) in enumerate(cells):
            if left + l <= pt[0] < left + r and top + t <= pt[1] < top + b:
                return pops.get(f"over{i}", pops["drag"])
        return pops["drag"]

    def frame(pt, dragging, pop, shown=1.0):
        def desktop(img):
            img.alpha_composite(picture, home)
            label(img, "photo.png", home[0] + 42, home[1] + 70)
        img = scene.draw(pop, shown, desktop)
        if dragging:
            ghost = picture.copy()
            ghost.putalpha(ghost.getchannel("A").point(lambda v: v * 3 // 4))
            img.alpha_composite(ghost, (pt[0] - 30, pt[1] - 20))
        img.alpha_composite(pointer, pt)
        return img

    frames = []

    def hold(pt, dragging, pop, ms):
        frames.append((frame(pt, dragging, pop), ms))

    def move(a, b, ms, dragging):
        steps = round(ms / 40)
        for k in range(1, steps + 1):
            t = ease(k / steps)
            pt = (round(a[0] + (b[0] - a[0]) * t), round(a[1] + (b[1] - a[1]) * t))
            frames.append((frame(pt, dragging, state(pt) if dragging else rest), 40))

    start = (W - 40, 250)
    hold(start, False, rest, 700)
    move(start, grab, 600, False)
    hold(grab, False, rest, 300)
    # Past a faded app and the unknown one, then onto one that opens pictures
    move(grab, middle(1), 1300, True)
    hold(middle(1), True, pops["drag"], 700)
    move(middle(1), middle(4), 700, True)
    hold(middle(4), True, pops.get("over4", pops["drag"]), 900)
    move(middle(4), middle(0), 900, True)
    hold(middle(0), True, pops["over0"], 1200)
    for k in range(1, 5):
        frames.append((frame(middle(0), False, rest, 1 - k / 4), 40))
    # The dropped file opens: Paint's window grows out of its item
    l, t, r, _ = cells[0]
    icon = icon_of(rest, (l, t, r))
    window = app_window(icon, "photo.png - Paint")
    source, target = middle(0), (W // 2, 150 + window.height // 2)

    def opened(k, alpha=1.0):
        img = frame(source, False, None)
        size = (max(2, round(window.width * (0.25 + 0.75 * k))), max(2, round(window.height * (0.25 + 0.75 * k))))
        win = window.resize(size, Image.LANCZOS) if k < 1 else window.copy()
        win.putalpha(win.getchannel("A").point(lambda v: round(v * alpha)))
        at = [round(source[i] + (target[i] - source[i]) * k - size[i] / 2) for i in (0, 1)]
        img.alpha_composite(win, (max(0, at[0]), max(0, at[1])))
        img.alpha_composite(pointer, source)
        return img

    for k in range(1, 9):
        frames.append((opened(ease(k / 8), min(1.0, k / 4)), 40))
    frames.append((opened(1), 2200))
    for k in range(1, 6):
        frames.append((opened(1, 1 - k / 5), 40))
    for k in range(1, 5):
        frames.append((frame(start, False, rest, k / 4), 40))
    write_gif(frames, "file-drop.gif", 256)


def keycap(img, key):
    text = {"Right": "→", "Left": "←"}.get(key, key)
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype("C:/Windows/Fonts/seguisym.ttf" if len(text) == 1 and not text.isalnum() else FONT, 34)
    w = max(72, round(d.textlength(text, font=font)) + 40)
    x, y = W - w - 24, 24
    d.rounded_rectangle([x, y, x + w, y + 60], 12, fill=(245, 245, 245, 255), outline=(150, 150, 150, 255), width=2)
    d.text((x + w / 2, y + 30), text, font=font, fill=(20, 20, 20, 255), anchor="mm")


def search_gif(scene):
    folder = RENDERS / "gif_search"
    frames, last = [], None
    for line in (folder / "list.txt").read_text().split("\n"):
        if not line:
            continue
        name, ms, key = line.split()
        last = card(Image.open(folder / name))
        img = scene.draw(last)
        if key != "-":
            keycap(img, key)
        frames.append((img, int(ms)))
    # Enter starts the app and the popup leaves; it comes back with its name
    rest = card(Image.open(folder / "000.png"))
    frames += [(scene.draw(last, 1 - k / 4), 40) for k in range(1, 5)]
    frames.append((scene.draw(None), 700))
    frames += [(scene.draw(rest, k / 4), 40) for k in range(1, 5)]
    write_gif(frames, "search.gif")


def stills():
    Image.open(RENDERS / "q45_running_dark.png").save(OUT / "running-apps.png", optimize=True)
    editor = Image.open(RENDERS / "q43_editor_shortcut_dark.png")
    editor.crop((0, 512, editor.width, editor.height)).save(OUT / "shortcut-key.png", optimize=True)
    main = Image.open(RENDERS / "q44_main_update_dark.png")
    main.crop((0, 0, main.width, 290)).save(OUT / "update-notice.png", optimize=True)


def main():
    scene = Scene()
    drop_gif(scene)
    search_gif(scene)
    stills()


if __name__ == "__main__":
    main()
