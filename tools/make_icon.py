# Draws res/app.ico: a bar with a pill in the middle. Only a placeholder until there is a real logo.
import os
from PIL import Image, ImageDraw

def draw(size):
    s = size * 8
    im = Image.new("RGBA", (s, s))
    d = ImageDraw.Draw(im)
    u = s / 32
    d.rounded_rectangle([2 * u, 4 * u, 30 * u, 28 * u], 6 * u, fill=(22, 30, 44, 255))
    d.rounded_rectangle([5 * u, 18 * u, 10 * u, 23 * u], 1.5 * u, fill=(96, 205, 255, 255))
    d.rounded_rectangle([12 * u, 18 * u, 27 * u, 23 * u], 2.5 * u, fill=(255, 255, 255, 255))
    return im.resize((size, size), Image.LANCZOS)

sizes = [16, 20, 24, 32, 48, 64, 256]
images = [draw(n) for n in sizes]
images[-1].save(os.path.join(os.path.dirname(__file__), "..", "res", "app.ico"), sizes=[(n, n) for n in sizes], append_images=images[:-1])
