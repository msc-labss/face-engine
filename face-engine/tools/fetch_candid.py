#!/usr/bin/env python3
"""Fetch local candid/event portraits for the face-engine evaluation identities.

Usage:  python3 tools/fetch_candid.py [outdir] [--per-person N] [--dry-run]

The output is a local-only dataset under `eval-data/candid/` by default. It
records the Wikimedia Commons title, URL and licence for every image in
`manifest.jsonl` and writes `dataset.json`. Images are not redistributed.
"""
import argparse
import datetime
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

UA = "face-engine-candid-eval/0.1 (local model evaluation; contact: local user)"
API = "https://commons.wikimedia.org/w/api.php"
QUERIES = ["speech", "rally", "town hall", "campaign"]
BAD = re.compile(
    r"signature|logo|grave|statue|painting|caricature|with |family|group|"
    r"montage|handshake|swearing|mugshot|protest|riot|poster|button|sticker|bumper",
    re.I,
)


def get(url: str, tries: int = 4) -> bytes:
    delay = 3.0
    for attempt in range(tries):
        request = urllib.request.Request(url, headers={"User-Agent": UA})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return response.read()
        except urllib.error.HTTPError as error:
            if error.code != 429 or attempt == tries - 1:
                raise
            time.sleep(delay)
            delay *= 2
    raise RuntimeError("unreachable")


def search(name: str, term: str, limit: int = 10):
    query = f'"{name}" {term} filetype:bitmap'
    params = {
        "action": "query",
        "format": "json",
        "generator": "search",
        "gsrsearch": query,
        "gsrnamespace": "6",
        "gsrlimit": str(limit),
        "prop": "imageinfo",
        "iiprop": "url|extmetadata",
        "iiurlwidth": "800",
    }
    url = API + "?" + urllib.parse.urlencode(params)
    data = json.loads(get(url))
    pages = data.get("query", {}).get("pages", {})
    results = []
    for page in pages.values():
        title = page.get("title", "")
        info = (page.get("imageinfo") or [{}])[0]
        thumb = info.get("thumburl")
        if not thumb or BAD.search(title):
            continue
        tokens = name.lower().split()
        first, last = tokens[0], tokens[-1]
        low = title.lower()
        if last not in low or first not in low:
            continue
        metadata = info.get("extmetadata", {})
        licence = metadata.get("LicenseShortName", {}).get("value", "unknown")
        results.append(
            {
                "title": title,
                "url": thumb,
                "license": licence,
                "page": info.get("descriptionurl", ""),
                "query": term,
            }
        )
    return results


def next_index(person_dir: str) -> int:
    """Return the next free numeric filename index in a person directory."""
    indices = []
    for item in os.listdir(person_dir):
        stem, _ = os.path.splitext(item)
        if stem.isdigit():
            indices.append(int(stem))
    return max(indices, default=-1) + 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("outdir", nargs="?", default="eval-data/candid")
    parser.add_argument("--per-person", type=int, default=4)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    outdir = args.outdir
    os.makedirs(outdir, exist_ok=True)
    manifest_path = os.path.join(outdir, "manifest.jsonl")
    seen_urls = set()
    if os.path.exists(manifest_path):
        with open(manifest_path, encoding="utf-8") as manifest:
            for line in manifest:
                try:
                    seen_urls.add(json.loads(line)["url"])
                except (KeyError, json.JSONDecodeError):
                    continue

    manifest = open(manifest_path, "a", encoding="utf-8")
    try:
        for name in PEOPLE:
            slug = name.lower().replace(" ", "_")
            person_dir = os.path.join(outdir, slug)
            os.makedirs(person_dir, exist_ok=True)
            candidates = []
            for term in QUERIES:
                try:
                    candidates.extend(search(name, term))
                except Exception as error:  # network hiccup: keep going
                    print(f"{name} [{term}]: search failed: {error}", file=sys.stderr)
                time.sleep(0.4)

            kept = 0
            next_file = next_index(person_dir)
            for candidate in candidates:
                if kept >= args.per_person:
                    break
                if candidate["url"] in seen_urls:
                    continue
                extension = os.path.splitext(
                    urllib.parse.urlsplit(candidate["url"]).path
                )[1].lower() or ".jpg"
                if extension not in (".jpg", ".jpeg", ".png"):
                    continue
                if args.dry_run:
                    print(f"{name}: {candidate['title']} ({candidate['license']})")
                    kept += 1
                    continue
                destination = os.path.join(person_dir, f"{next_file}{extension}")
                try:
                    data = get(candidate["url"])
                except Exception as error:
                    print(f"  {candidate['title']}: download failed: {error}", file=sys.stderr)
                    continue
                if len(data) < 20_000:
                    continue
                with open(destination, "wb") as image:
                    image.write(data)
                seen_urls.add(candidate["url"])
                manifest.write(
                    json.dumps(
                        {
                            "person": name,
                            "file": destination,
                            "title": candidate["title"],
                            "url": candidate["url"],
                            "license": candidate["license"],
                            "page": candidate["page"],
                            "query": candidate["query"],
                        }
                    )
                    + "\n"
                )
                manifest.flush()
                kept += 1
                next_file += 1
            print(f"{name}: {kept} candidate(s)")
            time.sleep(1.0)
    finally:
        manifest.close()

    if not args.dry_run:
        metadata = {
            "name": "candid",
            "version": datetime.date.today().isoformat(),
            "source": "Wikimedia Commons",
            "licence": "per-image; see manifest.jsonl",
            "notes": "Event/speech portraits for the 20 evaluation identities; manual audit required; local-only",
        }
        with open(os.path.join(outdir, "dataset.json"), "w", encoding="utf-8") as out:
            json.dump(metadata, out, indent=2)
            out.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
