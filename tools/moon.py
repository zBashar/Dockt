# Makes the near side of the moon, as seen from the earth with north up, out of NASA's map of the whole moon
# (CGI Moon Kit, NASA's Scientific Visualization Studio, public domain) and prints it as a small grey picture.
import base64, io, math, urllib.request
from PIL import Image
url = "https://svs.gsfc.nasa.gov/vis/a000000/a004700/a004720/lroc_color_poles_2k.tif"
data = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "moon-map-fetch/1.0 (automated test run)"}), timeout=120).read()
whole = Image.open(io.BytesIO(data)).convert("L")
W, H = whole.size
print("MAP", W, H, len(data), flush=True)
big = 768
out = Image.new("L", (big, big), 0)
src, dst = whole.load(), out.load()
for py in range(big):
    y = 1 - (py + 0.5) / big * 2
    for px in range(big):
        x = (px + 0.5) / big * 2 - 1
        r2 = x * x + y * y
        if r2 > 1: continue
        z = math.sqrt(1 - r2)
        lon, lat = math.atan2(x, z), math.asin(y)
        u = (lon / (2 * math.pi) + 0.5) * W
        v = (0.5 - lat / math.pi) * H
        dst[px, py] = src[min(int(u), W - 1), min(int(v), H - 1)]
small = out.resize((256, 256), Image.LANCZOS)
png = io.BytesIO(); small.save(png, "PNG", optimize=True)
print("MOON " + base64.b64encode(png.getvalue()).decode(), flush=True)
