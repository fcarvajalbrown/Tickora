import argparse
import json
import statistics
import time
import urllib.parse
import urllib.request
from pathlib import Path

STORE = "https://store.steampowered.com"


def fetch(path, **query):
    url = f"{STORE}{path}?{urllib.parse.urlencode(query)}"
    with urllib.request.urlopen(url, timeout=30) as response:
        return json.load(response)


def hours(reviews, field):
    minutes = [r["author"][field] for r in reviews if r["author"].get(field)]
    return round(statistics.median(minutes) / 60, 1) if minutes else None


def collect(app, pages):
    details = fetch("/api/appdetails", appids=app, cc="us", l="english")[str(app)]["data"]
    reviews, cursor, summary = [], "*", None
    for _ in range(pages):
        page = fetch(
            f"/appreviews/{app}", json=1, filter="recent", language="all",
            purchase_type="steam", num_per_page=100, cursor=cursor,
        )
        summary = summary or page["query_summary"]
        reviews += page["reviews"]
        if not page["reviews"] or page["cursor"] == cursor:
            break
        cursor = page["cursor"]
        time.sleep(0.5)
    total = summary["total_reviews"]
    return {
        "app": app,
        "name": details["name"],
        "released": details["release_date"]["date"],
        "price_usd": details.get("price_overview", {}).get("initial", 0) / 100,
        "reviews": total,
        "positive_percent": round(100 * summary["total_positive"] / total) if total else None,
        "sampled": len(reviews),
        "median_hours_at_review": hours(reviews, "playtime_at_review"),
        "median_hours_total": hours(reviews, "playtime_forever"),
        "achievements": details.get("achievements", {}).get("total", 0),
        "languages": details.get("supported_languages", "").split("<br>")[0].count(",") + 1,
        "screenshots": len(details.get("screenshots", [])),
        "trailers": len(details.get("movies", [])),
    }


def table(rows):
    lines = [
        "| Game | Price (USD) | Reviews | Positive | Median hours at review | Achievements | Languages |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in sorted(rows, key=lambda r: r["price_usd"]):
        lines.append(
            f"| [{r['name'].replace('|', '/')}]({STORE}/app/{r['app']}) | {r['price_usd']:.2f} | {r['reviews']} "
            f"| {r['positive_percent']}% | {r['median_hours_at_review']} | {r['achievements']} | {r['languages']} |"
        )
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description="Compare Steam games by price, reviews and playtime")
    parser.add_argument("apps", nargs="+", type=int)
    parser.add_argument("--pages", type=int, default=2, help="review pages per game, 100 reviews each")
    parser.add_argument("--cache", type=Path, required=True, help="JSON file kept after every game and reused")
    args = parser.parse_args()
    done = json.loads(args.cache.read_text(encoding="utf-8")) if args.cache.exists() else {}
    for app in args.apps:
        if str(app) in done:
            continue
        try:
            done[str(app)] = collect(app, args.pages)
        except (OSError, KeyError, TypeError) as error:
            print(f"{app}: {error!r}")
            continue
        args.cache.write_text(json.dumps(done, indent=2, ensure_ascii=False), encoding="utf-8")
    print(table([done[str(a)] for a in args.apps if str(a) in done]))


if __name__ == "__main__":
    main()
