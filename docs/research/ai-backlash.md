# The backlash against AI in games and open source

What people object to, and how Tickora should describe itself. The approved line is "A Rust engine for first-person horror, for people and coding agents".

"Read" means the page was opened through a fetch tool that summarises and quotes it. "Search" means only a search summary was seen, so check the page before quoting it in public.

## Short answer

- Players and developers are mostly against generative AI in games, and most of all when it makes art, music, voices or writing.
- Being found out does more harm than saying it first. The worst cases began with a denial, or with AI work that players discovered.
- Open source projects object to unread code that costs other people time. Several accept agents when a person understands the result and says an agent was used.
- Tickora should say plainly that agents help build it, say what the person does, and make no claim about purity.

## Players

- Quantic Foundry asked 1,799 players between October and December 2025. 85% were negative about generative AI in games and 63% chose the most negative answer. Artwork, music, sound, story and dialogue drew the most dislike; difficulty that adapts drew less. People chose to answer, and most were men between 18 and 34 who play on PC, so this is not every player. ([GamesMarket](https://www.gamesmarket.global/quantic-foundry-most-gamers-are-negative-about-the-use-of-gen-ai-in-video-games), read)
- Clair Obscur: Expedition 33 lost two Indie Game Awards. The studio had agreed at submission that no generative AI was used, and then confirmed that it was. It said the textures were placeholders, and some reached the released game. ([Engadget](https://www.engadget.com/gaming/the-indie-game-awards-snatches-back-two-trophies-from-clair-obscur-over-its-use-of-generative-ai-164730842.html), read)
- The Alters shipped AI text, a graphic and some subtitles with nothing about it on its Steam page. The studio called the text a placeholder "mistakenly left in the game". ([Engadget](https://www.engadget.com/gaming/11-bit-studios-clarifies-its-ai-use-in-the-alters-after-player-outcry-220014181.html), read)
- 1666: Amsterdam and Crimson Desert apologised after players found AI art, and said it would be replaced. PC Gamer criticised the first apology for being about "any upset caused" and not about the cause. ([PC Gamer](https://www.pcgamer.com/software/ai/once-again-players-are-right-to-suspect-ai-was-used-in-a-game-once-again-a-dev-apologizes-for-using-ai-in-their-game/), [VGC](https://www.videogameschronicle.com/news/crimson-desert-developer-apologizes-for-accidental-inclusion-of-ai-art-promises-comprehensive-audit), search)
- Larian's director answered a report that the studio was "pushing hard" on AI by saying it was not replacing artists. Many fans were not satisfied. ([VGC](https://www.videogameschronicle.com/news/holy-f-guys-were-not-replacing-artists-larian-boss-responds-to-ai-backlash), search)

## Game developers

- The GDC survey published in January 2026, with more than 2,300 answers, has 52% saying generative AI is bad for the industry, up from 30% and 18% in the two years before. About 7% called it good. The most negative were visual and technical artists (64%), designers and writers (63%) and programmers (59%). 36% use it at work. ([GDC](https://gdconf.com/article/gdc-2026-state-of-the-game-industry-reveals-impact-of-layoffs-generative-ai-and-more/), read)
- A second GDC report in November 2026 has 55% negative, 35% mixed and 8% positive, with about 40% using it. ([80 Level](https://80.lv/articles/gdc-2026-survey-55-of-developers-consider-ai-s-impact-on-games-negative/), read)
- Some indie developers put a "No Gen AI" seal on their store pages. ([GamingOnLinux](https://www.gamingonlinux.com/2025/02/indie-devs-have-begun-adding-a-no-generative-ai-stamp-to-their-store-pages), search)
- Saying that everyone uses AI also drew anger. The makers of Demonschool replied that they "would rather cut off our own arms". ([PC Gamer](https://www.pcgamer.com/gaming-industry/we-would-rather-cut-off-our-own-arms-demonschool-developers-dispute-nexon-ceos-claim-that-every-game-company-is-now-using-ai-in-response-to-arc-raiders-backlash), search)

## Stores

- Steam's form asks about AI content that "ships with your game, and is consumed by players", such as artwork, sound, story and translation. Efficiency gains from AI tools are "not the focus". It asks for a written description, which players see on the store page. ([Steamworks](https://partner.steamgames.com/doc/gettingstarted/contentsurvey), [GamingOnLinux](https://www.gamingonlinux.com/2026/01/valve-tweak-steam-ai-disclosure-form-for-developers-to-clarify-its-for-content-consumed-by-players/), read)
- itch.io asks makers of assets whether a project contains AI output, and lists code as one of four kinds, beside graphics, sound and text. Its "no" answer adds a "No AI" tag. Whether games must answer is disputed in its forum. ([Engadget](https://www.engadget.com/ai/itchio-marketplace-now-requires-asset-creators-to-disclose-their-use-of-generative-ai-130031999.html), [itch.io forum](https://itch.io/t/4309690/generative-ai-disclosure-tagging?before=39), search)

## Open source and Rust

- Godot's Rémi Verschelde called low quality AI pull requests "draining and demoralizing". Hidden Folks developer Adriaan de Jongh said their authors "don't understand their own changes". ([The Register](https://www.theregister.com/2026/02/18/godot_maintainers_struggle_with_draining/), read) Godot later banned autonomous agents and large amounts of generated code in contributions. ([Hackaday](https://hackaday.com/2026/07/03/godots-new-contributing-policy-adds-barriers-for-ai-slop/), read)
- Bevy tolerates "careful human-driven AI use" in code. The person must understand every line and say that AI was used. AI may not make its media or write its public prose. Bevy dropped a full ban because it was punishing "disclosure, not use". ([Bevy](https://bevy.org/learn/contribute/policies/ai/), read)
- The Rust compiler's policy accepts asking, checking and reviewing with a language model and limits creating with one. It says there is no consensus inside the project. ([Rust Forge](https://forge.rust-lang.org/policies/llm-usage.html), read)
- On the Rust users forum, people worry about crates nobody looks after, and one says a tidy README no longer proves quality. Several do not mind where code comes from when it has tests, documentation and an owner. One thanked an author for writing down how each project was made. ([Rust users forum](https://users.rust-lang.org/t/what-is-the-sentiment-of-vibe-coded-crates/138748), read)

## How projects that use agents describe themselves

- Ghostty's policy says it is "written with plenty of AI assistance" and, in the next section, that it is "maintained by humans". It gives the reason for each rule. This is the closest model for us. ([Ghostty](https://raw.githubusercontent.com/ghostty-org/ghostty/main/AI_POLICY.md), read)
- Zed added a switch that turns off all its AI features, naming the reasons people gave. The Register later reported praise for it. Its README opens with what the editor is, and does not mention AI there. ([Zed](https://zed.dev/blog/disable-ai-features), [README](https://github.com/zed-industries/zed), read; [The Register](https://www.theregister.com/2026/04/30/zed_team_releases_version_10/), search)
- ThreeDog.js calls itself an engine "designed specifically for AI coding agents". Its forum post had no replies when read, so it tells us nothing about the wording. ([three.js forum](https://discourse.threejs.org/t/threedog-js-an-open-source-three-js-game-engine-built-for-ai-coding-agents/96718), read)
- A 2024 study found that the words "AI-powered" on a product lowered the wish to buy it, compared with "high tech". Its author advises saying what the thing does for the buyer. ([Fortune](https://fortune.com/2024/08/12/ai-products-artificial-intelligence-genai-drscaring-away-customers-management-journal-study/), search)

## What applies to Tickora

- "For people and coding agents" names people first and does not hide the agents. Keep both halves.
- Agents help write the engine's code, its asset scripts and its documents. The README says so before anyone has to ask.
- The demo's meshes come from scripts, and agents help write those scripts. That is close to what players dislike most, so "no AI art" and "handmade" are never used. Say how the pictures and sounds are made and link the credits.
- Some people will reject Tickora for using agents at all. Better wording does not change that, and arguing with them has gone badly for others.
- What helps with everyone else is proof that a person can check: tests, a playable demo, a list of limits and named sources.
- Bevy and Rust do not accept documents written by AI in their own projects. Posting our README there as if a person had written it alone would break the trust this page is about.
- Before the game goes on Steam or itch.io, someone has to list which shipped content agents helped make and answer the form from that list.

## Wording

| Use | Avoid | Why |
| --- | --- | --- |
| For people and coding agents | Built for coding agents | The second leaves the person out |
| You make the game, play it and judge it | The agent makes your game | Fear of being replaced drives much of the anger |
| Coding agents help build Tickora | Silence, or "handmade" | Late discovery is what turned cases into scandals |
| Agent, coding agent | AI-powered, AI-first, revolutionary | Buzzwords lower trust and say nothing |
| A tool beside you | A teammate, a co-author | Bevy and others keep authorship for people |
| You can also work without an agent | Everyone uses AI now | A choice was praised; the second drew anger |
| It repeats a run and checks the result | It makes games in minutes | The first can be checked |
| No AI model runs in the demo | No AI | The first is true, the second is not |

If someone asks, answer the question in one or two plain sentences and link the README section. Do not joke about it, and do not apologise for people being upset without saying what was done.

## Not verified

- PC Gamer, VGC, Kotaku and GamesRadar pages were cut short or refused the fetch tool. Quotes marked "search" come from summaries.
- Quantic Foundry's own page refused the tool, and the search found no question about code compared with art. That players mind generated code less is likely from the pattern, and nobody here has shown it.
- Godot's own policy text was not opened, only Hackaday's summary.
- One article says a Rust project was attacked because its README said no person wrote a line of the code. It names no source and no critic, so it is not used above.
- No study was found that measures how a README with an AI section is received, and no statement on AI by Frictional Games.
- No reaction to an engine like Tickora was found, so the wording above is a judgement from nearby cases. It has not been tested on readers.
- How much of Tickora agents wrote has not been measured, so no text should give a share.
