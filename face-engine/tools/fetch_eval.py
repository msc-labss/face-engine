#!/usr/bin/env python3
"""Fetch candidate portraits for a local face-evaluation set.

Usage:  python3 tools/fetch_eval.py <outdir> [per_person]

Downloads up to four candidates per person from Wikimedia Commons, records the
licence for each file, and leaves face filtering to the engine (see README).
Nothing here is redistributed: the output directory is a local evaluation set.
"""
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

PEOPLE = [
    "Joe Biden", "Donald Trump", "Barack Obama", "George W. Bush",
    "Bill Clinton", "Hillary Clinton", "Kamala Harris", "Mike Pence",
    "Nancy Pelosi", "Mitt Romney", "Bernie Sanders", "Elizabeth Warren",
    "Ted Cruz", "Marco Rubio", "Pete Buttigieg", "Condoleezza Rice",
    "Colin Powell", "Alexandria Ocasio-Cortez", "John McCain", "Al Gore",
]

UA = "face-engine-eval/0.1 (local model evaluation; contact: local user)"
API = "https://commons.wikimedia.org/w/api.php"
BAD = re.compile(
    r"signature|logo|grave|statue|painting|caricature|with |family|group|"
    r"swearing|rally|convention|debate|speech|handshake|montage|campaign",
    re.I,
)


def get(url: str, tries: int = 4) -> bytes:
    delay = 3.0
    for attempt in range(tries):
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            if e.code != 429 or attempt == tries - 1:
                raise
            time.sleep(delay)
            delay *= 2
    raise RuntimeError("unreachable")


def search(name: str, limit: int = 10):
    q = f'"{name}" portrait filetype:bitmap'
    params = {
        "action": "query", "format": "json", "generator": "search",
        "gsrsearch": q, "gsrnamespace": "6", "gsrlimit": str(limit),
        "prop": "imageinfo", "iiprop": "url|extmetadata", "iiurlwidth": "800",
    }
    url = API + "?" + urllib.parse.urlencode(params)
    data = json.loads(get(url))
    pages = data.get("query", {}).get("pages", {})
    out = []
    for p in pages.values():
        title = p.get("title", "")
        info = (p.get("imageinfo") or [{}])[0]
        thumb = info.get("thumburl")
        if not thumb or BAD.search(title):
            continue
        # Require given name as well as surname: "Mike Pence" must not match
        # "Karen Pence" (a real mistake this filter caught the hard way).
        tokens = name.lower().split()
        first, last = tokens[0], tokens[-1]
        low = title.lower()
        if last not in low:
            continue
        if first not in low:
            print(f"  skipped (given name missing): {title}")
            continue
        meta = info.get("extmetadata", {})
        lic = meta.get("LicenseShortName", {}).get("value", "unknown")
        out.append({"title": title, "url": thumb, "license": lic,
                    "page": info.get("descriptionurl", "")})
    return out


def main():
    outdir = sys.argv[1] if len(sys.argv) > 1 else "eval-data"
    per_person = int(sys.argv[2]) if len(sys.argv) > 2 else 4
    os.makedirs(outdir, exist_ok=True)
    manifest_path = os.path.join(outdir, "manifest.jsonl")
    seen_urls = set()
    with open(manifest_path, "a", encoding="utf-8") as manifest:
        for name in PEOPLE:
            slug = name.lower().replace(" ", "_")
            person_dir = os.path.join(outdir, slug)
            os.makedirs(person_dir, exist_ok=True)
            try:
                candidates = search(name)
            except Exception as e:  # network hiccup: keep going
                print(f"{name}: search failed: {e}")
                continue
            kept = 0
            for cand in candidates:
                if kept >= per_person:
                    break
                if cand["url"] in seen_urls:
                    continue
                # thumburl carries query parameters; take the path extension.
                ext = os.path.splitext(urllib.parse.urlsplit(cand["url"]).path)[1].lower() or ".jpg"
                if ext not in (".jpg", ".jpeg", ".png"):
                    continue
                dest = os.path.join(person_dir, f"{kept}{ext}")
                try:
                    data = get(cand["url"])
                except Exception as e:
                    print(f"  {cand['title']}: download failed: {e}")
                    continue
                if len(data) < 20_000:
                    continue
                with open(dest, "wb") as fh:
                    fh.write(data)
                seen_urls.add(cand["url"])
                manifest.write(json.dumps({
                    "person": name, "file": dest, "title": cand["title"],
                    "url": cand["url"], "license": cand["license"],
                    "page": cand["page"],
                }) + "\n")
                kept += 1
                time.sleep(0.3)
            print(f"{name}: {kept} candidate(s)")
            time.sleep(1.5)


if __name__ == "__main__":
    main()
