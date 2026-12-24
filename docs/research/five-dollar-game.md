# What a 5 USD horror game on Steam has

Why this exists: Felipe approves 1.0.0 when a game made with Tickora is worth at least 5 USD on Steam. This page says what that means in practice.

## Short answer

- Price 5 to 8 USD, about 2 hours, one strong idea.
- It must run without crashes. That matters more than length.
- The store page must promise exactly what the game does.

## Comparable games

Prices and counts come from Steam's store data for the United States. The list was picked by hand from known games, so it shows successes and not the average. Full price is before any sale. Rerun it with `tools/steam_compare/steam_compare.py`.

| Game | Full price (USD) | Recommendations | Achievements | Languages | Pictures | Trailers | Released |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [[Chilla's Art] The Convenience Store / 夜勤事件](https://store.steampowered.com/app/1228520) | 2.99 | 3097 | 5 | 3 | 6 | 1 | Feb 17, 2020 |
| [[Chilla's Art] Okaeri / おかえり](https://store.steampowered.com/app/1147960) | 2.99 | 772 | 4 | 29 | 14 | 1 | Sep 6, 2019 |
| [Fears to Fathom - Norwood Hitchhike](https://store.steampowered.com/app/1763050) | 4.99 | 3373 | 6 | 6 | 9 | 1 | Jan 6, 2022 |
| [Fears to Fathom - Carson House](https://store.steampowered.com/app/2120900) | 4.99 | 2920 | 5 | 6 | 10 | 1 | Jan 9, 2023 |
| [[Chilla's Art] Aka Manto / 赤マント](https://store.steampowered.com/app/1130620) | 4.99 | 1104 | 13 | 3 | 7 | 2 | Sep 23, 2019 |
| [[Chilla's Art] Onryo / 怨霊](https://store.steampowered.com/app/1267310) | 4.99 | 177 | 9 | 2 | 8 | 1 | Apr 24, 2020 |
| [BEHIND THESE EYES: A Short Horror Story](https://store.steampowered.com/app/666620) | 4.99 | 0 | 0 | 1 | 9 | 4 | Aug 17, 2017 |
| [[Chilla's Art] Jisatsu / 自撮](https://store.steampowered.com/app/2716110) | 5.99 | 572 | 9 | 14 | 12 | 1 | Dec 15, 2023 |
| [Iron Lung](https://store.steampowered.com/app/1846170) | 7.99 | 10380 | 7 | 1 | 6 | 1 | Mar 9, 2022 |
| [Fears to Fathom® - Scratch Creek](https://store.steampowered.com/app/4121170) | 7.99 | 8984 | 10 | 8 | 10 | 1 | Jun 10, 2026 |
| [[Chilla's Art] Parasocial / パラソーシャル](https://store.steampowered.com/app/2314720) | 7.99 | 1572 | 5 | 13 | 9 | 1 | Aug 25, 2023 |
| [[Chilla's Art] Hanako / 花子さん](https://store.steampowered.com/app/1400290) | 7.99 | 233 | 9 | 2 | 10 | 1 | Dec 11, 2020 |
| [Summer of '58](https://store.steampowered.com/app/1609080) | 8.99 | 4588 | 24 | 15 | 11 | 1 | Jul 21, 2021 |
| [Fears to Fathom - Ironbark Lookout](https://store.steampowered.com/app/2506160) | 9.99 | 6375 | 5 | 9 | 9 | 1 | Oct 20, 2023 |
| [Penumbra Overture](https://store.steampowered.com/app/22180) | 9.99 | 3889 | 0 | 1 | 17 | 1 | Mar 6, 2009 |
| [Mouthwashing](https://store.steampowered.com/app/2475490) | 12.99 | 35459 | 18 | 16 | 7 | 4 | Sep 26, 2024 |
| [Amnesia: The Bunker](https://store.steampowered.com/app/1944430) | 24.99 | 10976 | 44 | 8 | 5 | 7 | Jun 6, 2023 |

What stands out in this list: small horror games sit at 3 to 10 USD, most have 5 to 13 achievements, one trailer and 6 to 14 pictures, and many are translated into several languages.

## What players complain about

[Steam Page Analyzer](https://www.steampageanalyzer.com/blog/indie-horror-game-mistakes-steam-reviews) sorted 9,566 reviews of 47 indie psychological horror games. It is one source, and its categories were sorted by a language model.

- "Very short" is the most common complaint (406 reviewers) and hurts little: 79% of those reviews are positive.
- "Not worth its price" is rarer (71 reviewers) and hurts most: only 14% recommend the game.
- Walking with little to do: 31% recommend.
- Crashes are rated the most severe problem. Bugs follow shortness in number.
- Its advice: 1.5 to 3 hours for 8 USD or less; checkpoints just before deadly parts; more than one way out of a chase; no forced slow walking.

Steam refunds a game played for under two hours within 14 days. A 90-minute horror game, Summer of '58, became known for its refunds; its developer [stopped making games for a time](https://pcgamer.com/indie-dev-leaves-industry-indefinitely-thanks-to-exploitation-of-steams-refund-policy). [One analysis](https://www.gamedeveloper.com/business/analysis-what-s-with-steam-refunds-and-short-games-) says most short games do not see such rates.

## Done check for "worth 5 USD"

Proposed, for Felipe to change:

1. A person who has not seen the game needs 1.5 to 3 hours to finish it.
2. Three such people finish it without a crash or getting stuck.
3. At least three of five such players say they would pay 5 USD, asked before they hear the price of anything else.
4. It has saves, settings, key remapping, subtitles, and English and Spanish.
5. It runs at 30 frames a second at 1920x1080 on a GTX 1080.
6. The store page has a trailer and pictures taken from the real game.

## Not known

- Playtimes and share of positive reviews: Steam's public review service sent every request back to its home page.
- Sales and income: the published medians disagree from about 290 USD to 15,000 USD, and none is for horror at 5 USD.
