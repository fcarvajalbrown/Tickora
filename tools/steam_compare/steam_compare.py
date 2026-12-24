import argparse
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

STORE = "https://store.steampowered.com"
FIELDS = "basic,price_overview,recommendations,achievements,release_date,screenshots,movies"


def fetch(app):
    query = urllib.parse.urlencode({"appids": app, "cc": "us", "l": "english", "filters": FIELDS})
    with urllib.request.urlopen(f"{STORE}/api/appdetails?{query}", timeout=30) as response:
        return json.load(response)[str(app)]["data"]


def summarise(app, details):
    return {
        "app": app,
        "name": details["name"],
        "released": details["release_date"]["date"],
        "price_usd": details.get("price_overview", {}).get("initial", 0) / 100,
        "recommendations": details.get("recommendations", {}).get("total", 0),
        "achievements": details.get("achievements", {}).get("total", 0),
        "languages": details.get("supported_languages", "").split("<br>")[0].count(",") + 1,
        "screenshots": len(details.get("screenshots", [])),
        "trailers": len(details.get("movies", [])),
    }


def table(rows):
    lines = [
        "| Game | Full price (USD) | Recommendations | Achievements | Languages | Pictures | Trailers | Released |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in sorted(rows, key=lambda r: (r["price_usd"], -r["recommendations"])):
        name = r["name"].replace("|", "/")
        lines.append(
            f"| [{name}]({STORE}/app/{r['app']}) | {r['price_usd']:.2f} | {r['recommendations']} "
            f"| {r['achievements']} | {r['languages']} | {r['screenshots']} | {r['trailers']} | {r['released']} |"
        )
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description="Compare Steam games by price, recommendations and store page")
    parser.add_argument("apps", nargs="+", type=int)
    parser.add_argument("--cache", type=Path, required=True, help="JSON file kept after every game and reused")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    done = json.loads(args.cache.read_text(encoding="utf-8")) if args.cache.exists() else {}
    failed = []
    for app in args.apps:
        if str(app) in done:
            continue
        try:
            done[str(app)] = summarise(app, fetch(app))
        except (OSError, KeyError, TypeError, ValueError) as error:
            failed.append(f"{app}: {error!r}")
            continue
        args.cache.write_text(json.dumps(done, indent=2, ensure_ascii=False), encoding="utf-8")
        time.sleep(0.5)
    print(table([done[str(app)] for app in args.apps if str(app) in done]))
    if failed:
        raise SystemExit("\n".join(failed))


if __name__ == "__main__":
    main()
