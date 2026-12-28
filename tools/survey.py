# Asks Wikimedia Commons for large, freely licensed pictures per line of tools/survey.txt and prints what it finds:
# CAND lines (one picture each) and SHEET lines (a small sheet of thumbnails as base64) for choosing by eye.
import base64, io, json, sys, time, urllib.parse, urllib.request, html, re
from PIL import Image, ImageDraw

AGENT = {"User-Agent": "wallpaper-survey/1.0 (automated test run)"}
FREE = ("cc by", "cc-by", "cc0", "public domain", "pd")

def get(url, tries=5):
    for n in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=40) as r:
                return r.read()
        except Exception as e:
            print("WAIT", n, str(e)[:80], flush=True)
            time.sleep(15 + 15 * n)
    return None

def plain(text):
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", text or ""))).strip()

for q, ask in enumerate(l.strip() for l in open(sys.argv[1], encoding="utf-8") if l.strip()):
    url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode({
        "action": "query", "format": "json", "generator": "search", "gsrnamespace": 6, "gsrlimit": 40,
        "gsrsearch": ask + " filetype:bitmap filew:>3000", "prop": "imageinfo",
        "iiprop": "url|size|mime|extmetadata", "iiurlwidth": 320})
    answer = None
    for again in range(5):
        answer = get(url)
        if answer and b'"error"' not in answer[:300]: break
        print("SLOW", again, (answer or b"")[:160], flush=True)
        time.sleep(35)
    pages = sorted((json.loads(answer).get("query", {}).get("pages", {}) if answer else {}).values(), key=lambda p: p.get("index", 0))
    kept = []
    for p in pages:
        i = (p.get("imageinfo") or [{}])[0]
        m = i.get("extmetadata", {})
        licence = plain(m.get("LicenseShortName", {}).get("value"))
        if i.get("mime") != "image/jpeg" or i.get("width", 0) < i.get("height", 0) * 1.3 or not licence.lower().startswith(FREE):
            continue
        kept.append((p["title"][5:].rsplit(".", 1)[0], plain(m.get("Artist", {}).get("value"))[:80], licence, m.get("LicenseUrl", {}).get("value", ""), i.get("descriptionurl", ""), i.get("url", ""), i.get("width"), i.get("height"), i.get("thumburl", "")))
        if len(kept) == 24: break
    print(f"ASK {q} {ask}: {len(pages)} found, {len(kept)} kept", flush=True)
    sheet = Image.new("RGB", (6 * 244, 4 * 142), (20, 20, 20))
    for n, k in enumerate(kept):
        print("CAND\t" + "\t".join(str(x) for x in (q, n) + k[:8]), flush=True)
        data = get(k[8])
        time.sleep(0.6)
        if not data: continue
        try:
            t = Image.open(io.BytesIO(data)).convert("RGB")
        except Exception:
            continue
        t.thumbnail((240, 138))
        x, y = (n % 6) * 244 + 2, (n // 6) * 142 + 2
        sheet.paste(t, (x, y))
        ImageDraw.Draw(sheet).text((x + 3, y + 2), str(n), fill=(255, 255, 0))
    out = io.BytesIO(); sheet.save(out, "JPEG", quality=62)
    print(f"SHEET {q} " + base64.b64encode(out.getvalue()).decode(), flush=True)
    time.sleep(22)
