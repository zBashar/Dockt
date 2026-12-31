# Fetches each picture of tools/look.txt at a middle size and prints it, for a look at it before it becomes a wallpaper.
import base64, io, sys, time, urllib.request
from PIL import Image
AGENT = {"User-Agent": "wallpaper-survey/1.0 (automated test run)"}
for n, url in enumerate(l.strip() for l in open(sys.argv[1], encoding="utf-8") if l.strip()):
    data = None
    # Only a few widths are handed out; the first that comes is taken.
    for width in ("960", "1920", "500"):
        try:
            data = urllib.request.urlopen(urllib.request.Request(url.replace("/1280px-", f"/{width}px-"), headers=AGENT), timeout=60).read(); break
        except Exception as e:
            print("WAIT", n, width, str(e)[:60], flush=True); time.sleep(3)
    if not data: print("NONE", n, flush=True); continue
    picture = Image.open(io.BytesIO(data)).convert("RGB")
    picture.thumbnail((1100, 760))
    out = io.BytesIO(); picture.save(out, "JPEG", quality=68)
    print(f"VIEW {n} " + base64.b64encode(out.getvalue()).decode(), flush=True)
    time.sleep(1)
