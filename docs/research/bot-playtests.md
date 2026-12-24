# Bot playtests: what a million runs can prove

Draft in progress. Findings so far; the measured speed, the bot set and the revised check follow.

## What others do

- Unity's case study of Rogue Racers reports [25,000 simulated games in four hours](https://unity3d.com/case-study/illogika) to find imbalances.
- Croteam's bot for The Talos Principle recorded how a person solved each puzzle, then replayed the solution on each new build and filed a bug when it was blocked ([Croteam on the PlayStation blog](https://blog.playstation.com/2015/09/25/the-talos-principle-on-ps4-designing-ai-to-test-a-game-about-ai/)).
- Ubisoft used [client bots](https://gdcvault.com/play/1026069) in The Division for mission playthroughs with reports and for performance data.
- King trained a network on player moves to [predict level difficulty](https://www.gwern.net/doc/reinforcement-learning/imitation-learning/2018-gudmundsson.pdf). It needs recorded play from many people.
- [Personas](https://arxiv.org/abs/1802.06881) are bots with different goals, driven by tree search.
- EA added [reinforcement learning](https://arxiv.org/abs/2307.11105) to an existing system of scripted bots, not in its place.
- [Go-Explore](https://arxiv.org/abs/2209.00570) saves positions and explores onward from them. It covered large 3D maps and beat curiosity-driven learning.
- [Softlocks](https://pcgworkshop.com/archive/cooper2025softlocks.pdf) can be found by checking that every reachable state can still reach the goal or a loss.

## Not shown by any source found

- A bot that predicts whether a horror game is frightening.
- A studio that publishes a check of one million bot runs before release.
