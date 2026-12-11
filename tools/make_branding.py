"""Draw the Pocket-iOS artwork: icon, Windows .ico and the animated launcher banner.

Everything is generated from code, so the colours can be changed here and the
launcher rebuilt. No third-party image is used.

    python tools/make_branding.py

Outputs:
    assets/branding/icon.png              1024x1024 app icon
    assets/branding/logo.png              icon + wordmark, for the README
    assets/branding/banner.png            still banner
    assets/branding/banner.gif            animated banner, used by the launcher
    launcher/assets/pocket.ico            Windows icon (16 to 256 px)
    launcher/assets/banner.gif            copy the launcher embeds
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "branding"
LAUNCHER_ASSETS = ROOT / "launcher" / "assets"
FONT = ROOT / "tools" / "fonts" / "BebasNeue-Regular.ttf"

MAGENTA = (255, 45, 120)
PURPLE = (122, 43, 255)
CYAN = (0, 229, 255)
INK = (8, 10, 18)
SKY_TOP = (24, 8, 46)
SKY_MID = (86, 20, 92)
SKY_LOW = (255, 96, 122)
SEA = (30, 10, 48)


def gradient(size, top, bottom):
    base = Image.linear_gradient("L").resize(size, Image.BILINEAR)
    return ImageOps.colorize(base, top, bottom).convert("RGB")


def rounded_mask(size, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius, fill=255)
    return mask


def sun(diameter, top=CYAN, bottom=(255, 220, 120)):
    img = gradient((diameter, diameter), top, bottom).convert("RGBA")
    mask = Image.new("L", (diameter, diameter), 0)
    ImageDraw.Draw(mask).ellipse([0, 0, diameter - 1, diameter - 1], fill=255)
    # scan lines: cut a few horizontal bands out of the lower half
    cut = ImageDraw.Draw(mask)
    for i in range(6):
        y = int(diameter * 0.55) + i * max(3, diameter // 34)
        cut.rectangle([0, y, diameter, y + max(2, diameter // 60)], fill=0)
    img.putalpha(mask)
    return img


def palm(draw, x, y, height, spread, color, flip=False):
    """A simple silhouette palm: bent trunk plus fronds."""
    sign = -1 if flip else 1
    trunk = [(x, y)]
    for i in range(1, 9):
        t = i / 8
        trunk.append((x + sign * int(14 * t * t), y - int(height * t)))
    draw.line(trunk, fill=color, width=max(3, height // 26), joint="curve")
    top_x, top_y = trunk[-1]
    for angle, length in ((-70, spread), (-35, spread * 0.9), (0, spread), (35, spread * 0.9), (70, spread)):
        import math

        rad = math.radians(angle)
        tip = (top_x + int(length * math.sin(rad) * sign), top_y - int(length * 0.55 * math.cos(rad)))
        mid = ((top_x + tip[0]) // 2, (top_y + tip[1]) // 2 - length // 5)
        draw.line([(top_x, top_y), mid], fill=color, width=max(2, height // 40))
        draw.line([mid, tip], fill=color, width=max(2, height // 46))


def phone(size, radius_ratio=0.18, glow=True):
    """A phone body with a sunset screen, on a transparent canvas."""
    w, h = size
    body = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(body)
    radius = int(w * radius_ratio)
    d.rounded_rectangle([0, 0, w - 1, h - 1], radius, fill=(4, 5, 10, 255))
    rim = Image.new("RGBA", size, (0, 0, 0, 0))
    rd = ImageDraw.Draw(rim)
    rd.rounded_rectangle([0, 0, w - 1, h - 1], radius, outline=CYAN + (255,), width=max(2, w // 90))
    body = Image.alpha_composite(body, rim)

    inset = int(w * 0.055)
    sw, sh = w - inset * 2, h - inset * 2
    screen = gradient((sw, sh), SKY_MID, SKY_LOW)
    sd = ImageDraw.Draw(screen)
    # water
    sd.rectangle([0, int(sh * 0.62), sw, sh], fill=(40, 10, 60))
    # sun
    s = sun(int(sw * 0.62))
    screen.paste(s, (int(sw * 0.19), int(sh * 0.20)), s)
    # palms
    palm(sd, int(sw * 0.16), int(sh * 0.66), int(sh * 0.28), int(sw * 0.13), (6, 6, 14))
    palm(sd, int(sw * 0.88), int(sh * 0.68), int(sh * 0.24), int(sw * 0.11), (6, 6, 14), flip=True)
    # horizon glow
    glow = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([int(sw * 0.12), int(sh * 0.44), int(sw * 0.88), int(sh * 0.70)], fill=(255, 120, 170, 90))
    glow = glow.filter(ImageFilter.GaussianBlur(max(2, sw // 18)))
    screen = Image.alpha_composite(screen.convert("RGBA"), glow)

    mask = rounded_mask((sw, sh), int(sw * 0.12))
    body.paste(screen, (inset, inset), mask)

    if glow:
        halo = Image.new("RGBA", (w + w // 2, h + h // 2), (0, 0, 0, 0))
        ImageDraw.Draw(halo).rounded_rectangle(
            [w // 4, h // 4, w // 4 + w, h // 4 + h], int(w * radius_ratio), fill=MAGENTA + (110,)
        )
        halo.putalpha(halo.getchannel("A").filter(ImageFilter.GaussianBlur(w // 6)))
        canvas = Image.new("RGBA", halo.size, (0, 0, 0, 0))
        canvas.alpha_composite(halo)
        canvas.alpha_composite(body, (w // 4, h // 4))
        return canvas
    return body


def make_icon(size=1024):
    tile = gradient((size, size), (18, 12, 34), (6, 7, 14)).convert("RGBA")
    # faint grid floor
    grid = ImageDraw.Draw(tile)
    for i in range(1, 12):
        y = int(size * 0.72) + i * int(size * 0.024)
        grid.line([(0, y), (size, y)], fill=(70, 30, 90, 90), width=max(1, size // 512))
    for i in range(-6, 7):
        x = size // 2 + i * int(size * 0.09)
        grid.line([(x, int(size * 0.74)), (size // 2 + i * int(size * 0.26), size)], fill=(70, 30, 90, 70), width=max(1, size // 512))

    # stars
    for i in range(40):
        sx, sy = (i * 97) % size, (i * 53) % int(size * 0.6)
        r = max(1, size // 400)
        grid.ellipse([sx, sy, sx + r, sy + r], fill=(220, 220, 255, 120))

    ph = phone((int(size * 0.34), int(size * 0.66)))
    tile.alpha_composite(ph, ((size - ph.width) // 2, int(size * 0.14)))
    tile.putalpha(rounded_mask((size, size), int(size * 0.22)))
    return tile


def make_banner(frame=0, frames=30, size=(560, 132)):
    w, h = size
    img = gradient((w, h), SKY_TOP, SKY_MID).convert("RGBA")
    d = ImageDraw.Draw(img)
    # sky glow
    d.rectangle([0, int(h * 0.55), w, h], fill=SEA)
    horizon = int(h * 0.58)
    d.rectangle([0, horizon, w, h], fill=(28, 9, 46))

    phase = frame / frames
    # sun with a slow halo pulse
    dia = int(h * 0.72)
    s = sun(dia)
    sx, sy = int(w * 0.60) - dia // 2, horizon - int(dia * 0.62) - 4
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    halo_d = int(dia * (1.35 + 0.08 * phase))
    ImageDraw.Draw(halo).ellipse(
        [sx + dia // 2 - halo_d // 2, sy + dia // 2 - halo_d // 2, sx + dia // 2 + halo_d // 2, sy + dia // 2 + halo_d // 2],
        fill=(255, 90, 160, 70),
    )
    halo = halo.filter(ImageFilter.GaussianBlur(14))
    img = Image.alpha_composite(img, halo)
    img.paste(s, (sx, sy), s)

    d = ImageDraw.Draw(img)
    # sea reflection
    for i in range(9):
        y = horizon + 6 + i * max(3, h // 26)
        width = int(w * (0.30 - i * 0.02))
        d.line([(int(w * 0.60) - width // 2, y), (int(w * 0.60) + width // 2, y)], fill=(255, 140, 180, 120 - i * 10), width=2)

    palm(d, int(w * 0.03), int(h * 0.95), int(h * 0.62), int(h * 0.30), (5, 5, 12))
    palm(d, int(w * 0.97), int(h * 0.98), int(h * 0.52), int(h * 0.26), (5, 5, 12), flip=True)

    # city skyline
    sky = Image.new("RGBA", (w, 40), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sky)
    for i in range(0, w, 18):
        height = 8 + ((i * 37) % 20)
        sd.rectangle([i, 30 - height, i + 12, 30], fill=(22, 10, 38, 255))
    img.alpha_composite(sky, (0, horizon - 24))

    # phone on the right, bobbing one pixel
    ph = phone((int(h * 0.52), int(h * 0.86)))
    bob = 1 if frame % 15 < 7 else 0
    img.alpha_composite(ph, (int(w - h * 0.52 - 10), int(h * 0.05) - bob))

    # moving light sweep
    sweep = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    x = int(-w * 0.3 + (w * 1.6) * phase)
    ImageDraw.Draw(sweep).polygon([(x, h), (x + w * 0.16, h), (x + w * 0.30, 0), (x + w * 0.14, 0)], fill=(190, 235, 255, 26))
    sweep = sweep.filter(ImageFilter.GaussianBlur(6))
    img = Image.alpha_composite(img, sweep)

    # dark scrim behind the wordmark, so the text reads over the sun
    scrim = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sdw = ImageDraw.Draw(scrim)
    scrim_w = int(w * 0.52)
    for x in range(scrim_w):
        alpha = int(190 * (1 - x / scrim_w))
        sdw.line([(x, 0), (x, h)], fill=(6, 6, 14, alpha))
    img = Image.alpha_composite(img, scrim)

    # wordmark
    d = ImageDraw.Draw(img)
    try:
        big = ImageFont.truetype(str(FONT), int(h * 0.40))
        small = ImageFont.truetype(str(FONT), int(h * 0.16))
    except OSError:
        big = small = ImageFont.load_default()
    d.text((int(w * 0.035), int(h * 0.26)), "POCKET-iOS", font=big, fill=(255, 255, 255, 255))
    d.text((int(w * 0.042), int(h * 0.70)), "REAL iOS 27 ON GTA VI", font=small, fill=CYAN + (255,))

    border = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle(
        [0, 0, w - 1, h - 1], 12, outline=(90, 170, 255, 160), width=2
    )
    return Image.alpha_composite(img, border)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    LAUNCHER_ASSETS.mkdir(parents=True, exist_ok=True)

    icon = make_icon(1024)
    icon.save(OUT / "icon.png")

    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    icon.save(LAUNCHER_ASSETS / "pocket.ico", sizes=ico_sizes)
    icon.resize((256, 256), Image.LANCZOS).save(OUT / "pocket-256.png")

    still = make_banner(0)
    still.convert("RGB").save(OUT / "banner.png")

    frames = [make_banner(i).convert("P", palette=Image.ADAPTIVE, colors=128) for i in range(30)]
    frames[0].save(
        LAUNCHER_ASSETS / "banner.gif",
        save_all=True,
        append_images=frames[1:],
        duration=70,
        loop=0,
        optimize=True,
    )
    (LAUNCHER_ASSETS / "banner.gif").replace(OUT / "banner.gif") if False else None
    import shutil

    shutil.copyfile(LAUNCHER_ASSETS / "banner.gif", OUT / "banner.gif")

    # README logo: icon on the left, wordmark on the right
    logo = Image.new("RGBA", (1280, 320), (0, 0, 0, 0))
    logo.alpha_composite(icon.resize((280, 280), Image.LANCZOS), (20, 20))
    try:
        font = ImageFont.truetype(str(FONT), 150)
        small = ImageFont.truetype(str(FONT), 52)
    except OSError:
        font = small = ImageFont.load_default()
    d = ImageDraw.Draw(logo)
    d.text((330, 40), "POCKET-iOS", font=font, fill=(255, 255, 255, 255))
    d.text((336, 200), "REAL iOS 27 ON GTA VI 3D PHONE", font=small, fill=CYAN + (255,))
    logo.save(OUT / "logo.png")

    for name in ["icon.png", "logo.png", "banner.png", "banner.gif", "pocket-256.png"]:
        print(name, (OUT / name).stat().st_size)
    for name in ["pocket.ico", "banner.gif"]:
        print("launcher/", name, (LAUNCHER_ASSETS / name).stat().st_size)


if __name__ == "__main__":
    main()
