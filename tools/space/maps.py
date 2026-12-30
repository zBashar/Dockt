"""Makes the pictures in src/space from the files NASA gives out (src/space/SOURCES.md says where each one lies).
python3 -I tools/space/maps.py <folder with the downloads> <folder to write to> [moon earth jupiter carina sky]"""
import sys
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom

Image.MAX_IMAGE_PIXELS = None
here, out = sys.argv[1], sys.argv[2]
what = sys.argv[3:] or ["moon", "earth", "jupiter", "carina", "sky"]


def small(i, size):
    return i.resize(size, Image.LANCZOS, reducing_gap=3.0)


def save(a, name, q, **more):
    i = a if isinstance(a, Image.Image) else Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8))
    i.save(f"{out}/{name}.jpg", quality=q, optimize=True, progressive=False, **more)


def blend(a, k):
    """Softer by k, and round the globe without a seam."""
    return gaussian_filter(a, k, mode=("nearest", "wrap"))


if "moon" in what:
    W, H = 4096, 2048
    c = np.asarray(small(Image.open(f"{here}/moon8.tif").convert("RGB"), (W, H)).convert("L")).astype(np.float32) / 255
    print("moon ground", c.min(), c.mean(), np.percentile(c, [1, 50, 99]))
    save(c, "moon", 86)
    high = np.asarray(Image.open(f"{here}/ldem16.tif")).astype(np.float32) * 0.5  # half metres
    high = np.asarray(Image.fromarray(high).resize((W, H), Image.BICUBIC))
    step = 2 * np.pi * 1737400 / W
    lat = (0.5 - (np.arange(H) + 0.5) / H) * np.pi
    east = (np.roll(high, -1, 1) - np.roll(high, 1, 1)) / (2 * step * np.maximum(np.cos(lat), 0.08))[:, None]
    north = -np.gradient(high, step, axis=0)
    for name, s in (("east", east), ("north", north)):
        s = s * 2.4
        print(name, np.percentile(np.abs(s), [50, 90, 99]))
        save(0.5 + 0.5 * np.sign(s) * np.sqrt(np.minimum(np.abs(s) / 1.35, 1)), f"moon-{name}", 66)

if "earth" in what:
    W, H = 4096, 2048
    i = Image.open(f"{here}/day.jpg"); i.draft("RGB", (W * 2, H * 2))
    save(small(i, (W, H)), "earth-day", 84)
    i = Image.open(f"{here}/night.jpg"); i.draft("RGB", (W * 2, H * 2))
    n = np.asarray(small(i, (W, H))).astype(np.float32) / 255
    # Only the lamps: the ground of that map is a dark blue, taken away here.
    lamps = np.clip((n[..., 0] - 0.13) / 0.8, 0, 1)
    save(lamps, "earth-night", 82)
    # The clouds: what a map with clouds has more than the same map without them.
    w = np.asarray(small(Image.open(f"{here}/flat_earth_Largest_still-0330.tif"), (W, H))).astype(np.float32) / 255
    g = np.asarray(Image.open(f"{here}/earth_noClouds-0330.tif").resize((W, H), Image.BICUBIC)).astype(np.float32) / 255
    a = ((w - g) * (1 - g)).sum(2) / np.maximum(((1 - g) ** 2).sum(2), 0.05)
    # Near a coast the two do not match to the pixel: there the surroundings say how much cloud there is.
    edge = np.abs(np.asarray(Image.open(f"{here}/earth_noClouds-0330.tif").convert("L").resize((W, H), Image.BICUBIC)).astype(np.float32) / 255 - blend(g.mean(2), 3))
    trust = np.clip(1 - (edge - 0.02) / 0.05, 0.02, 1)
    a = np.clip(a, 0, 1)
    fill = blend(a * trust, 3) / np.maximum(blend(trust, 3), 1e-3)
    a = a * trust + fill * (1 - trust)
    # Over snow nothing can be told apart: towards the poles clouds of the middle latitudes are mirrored in.
    lat = np.abs(0.5 - (np.arange(H) + 0.5) / H) * 180
    m = np.clip((lat - 46) / 9, 0, 1)[:, None]
    rows = np.arange(H); up = rows < H / 2
    at = np.where(up, 0.5 - (92 - lat) / 180, 0.5 + (92 - lat) / 180) * H
    other = np.roll(a[np.clip(at, 0, H - 1).astype(int)], W // 3, 1)
    a = np.where(lat[:, None] > 46, a * (1 - m) + other * m, a)
    # Round the poles all meridians meet: there the clouds are made longer sideways, or they would form a star.
    for y in range(H):
        far = lat[y]
        if far > 62:
            k = min(1 / max(np.cos(np.radians(far)), 0.004), 250) * (far - 62) / 6
            a[y] = gaussian_filter(a[y], k, mode="wrap")
    save(np.clip((a - 0.03) / 0.9, 0, 1), "earth-clouds", 80)

if "jupiter" in what:
    save(small(Image.open(f"{here}/jup.tif").convert("RGB"), (3600, 1800)), "jupiter", 88)

if "carina" in what:
    save(small(Image.open(f"{here}/carinabig.tif").convert("RGB"), (5120, 2965)), "carina", 80)

if "sky" in what:
    import OpenEXR
    p = OpenEXR.File(f"{here}/mw8.exr").channels()
    a = (p["RGB"] if "RGB" in p else p["RGBA"]).pixels[..., :3].astype(np.float32)
    a = a[::2, ::2] / 4 + a[1::2, ::2] / 4 + a[::2, 1::2] / 4 + a[1::2, 1::2] / 4
    a = gaussian_filter(a, (0.8, 0.8, 0), mode=("nearest", "wrap", "nearest"))
    print("sky", a.shape, np.percentile(a, [1, 50, 90, 99, 99.9, 100]))
    save(np.clip(a / np.percentile(a, 99.9), 0, 1) ** (1 / 2.2), "milky-way", 80)
