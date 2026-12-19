"""Draw the original cart, seed-storm pickup and directional warning marker."""
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1] / "assets/sprites"
INK = "#20343e"
STEEL = "#8bb7ad"


def cart():
    im = Image.new("RGBA", (116, 68))
    d = ImageDraw.Draw(im)
    d.ellipse((8, 46, 109, 65), fill=(18, 30, 33, 82))
    for x in (26, 78):
        d.rounded_rectangle((x, 41, x + 10, 57), 3, fill="#446562", outline=INK, width=2)
        d.ellipse((x - 1, 51, x + 12, 65), fill=INK)
        d.ellipse((x + 2, 53, x + 9, 61), fill="#789798")
        d.point((x + 4, 55), fill="#ddf4d6")
    d.rounded_rectangle((7, 15, 112, 24), 4, fill=STEEL, outline=INK, width=3)
    d.polygon([(12, 23), (95, 20), (103, 26), (103, 48), (27, 54), (12, 47)],
              fill=INK)
    d.polygon([(15, 26), (26, 31), (26, 50), (15, 45)], fill="#547c72")
    d.polygon([(29, 30), (99, 25), (99, 45), (29, 50)], fill="#75b5a2")
    d.line([(29, 33), (98, 28)], fill="#d6e7c1", width=2)
    d.polygon([(13, 16), (88, 11), (103, 19), (103, 26), (27, 31), (11, 24)],
              fill="#d5e6cb", outline=INK, width=2)
    d.polygon([(15, 17), (87, 13), (98, 19), (28, 25)], fill="#f8ecd1")
    for x, y in [(23, 9), (38, 8), (53, 7)]:
        d.rounded_rectangle((x, y, x+15, y+11), 3, fill="#eec474", outline=INK, width=2)
        d.line((x+3, y+3, x+12, y+2), fill="#fff4d4", width=2)
    d.rounded_rectangle((66, 32, 87, 44), 4, fill="#e75f69", outline=INK)
    d.arc((70, 32, 82, 40), 0, 180, fill="#fbeab6", width=2)
    return im


def blaster():
    im = Image.new("RGBA", (96, 72))
    d = ImageDraw.Draw(im)
    d.ellipse((10, 51, 86, 64), fill=(21, 37, 44, 70))
    d.rounded_rectangle((27, 34, 54, 60), 6, fill="#d8ac66", outline=INK, width=4)
    d.line([(34, 43), (36, 53)], fill="#ffdf9e", width=3)
    d.rounded_rectangle((13, 16, 80, 45), 12, fill="#6ca749", outline=INK, width=4)
    d.rounded_rectangle((20, 20, 72, 34), 7, fill="#a7d873")
    for x in (25, 38, 51):
        d.arc((x, 15, x+14, 45), 90, 250, fill="#438348", width=3)
    d.ellipse((58, 11, 87, 45), fill="#bbd078", outline=INK, width=4)
    d.ellipse((64, 17, 82, 39), fill="#ed687b", outline="#f3cf94", width=2)
    for x, y in [(71, 22), (75, 28), (69, 31)]:
        d.ellipse((x, y, x+2, y+3), fill=INK)
    d.ellipse((9, 24, 24, 40), fill="#e79c65", outline=INK, width=3)
    return im


def warning():
    im = Image.new("RGBA", (224, 64))
    d = ImageDraw.Draw(im)
    d.polygon([(0,32),(223,2),(223,62)], fill=(244,89,112,50))
    for x in range(8,224,25):
        w = min(15,223-x)
        for side in (-1,1):
            y = 32 + side * int(x*30/223)
            yy = 32 + side * int((x+w)*30/223)
            d.line((x,y,x+w,yy), fill=(255,229,179,225), width=2)
        d.line([(x,28),(x+5,32),(x,36)], fill=(255,182,178,210), width=2)
    return im


if __name__ == "__main__":
    for image, path in [(cart(), "map/lunch_cart.png"), (blaster(), "launchers/seed_storm.png"),
                        (warning(), "effects/melon_warning.png")]:
        image.save(ROOT / path, optimize=True)

