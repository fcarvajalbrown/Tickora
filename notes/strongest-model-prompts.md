# Prompts for the strongest model

From the official guide "Prompting Claude Fable 5.2", which also covers Mythos 5.2: https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-fable-5-2

- Give it the tasks where a normal agent returns something half right: hard, long, with several parts that have to fit. Give simple work to Opus 5.6.
- Start with the goal, why it matters and what done looks like, so it can judge its own work.
- Say that it owns the code and the design when it should improve the structure. It then also changes things nobody asked for, so read the whole diff. Leave the sentence out for a small change.
- Name the steps that need no approval, and give the reason for each limit. It follows "never" to the letter, so keep that word for what is truly forbidden, and leave out old cautions.
- Tell it to work through ordinary obstacles (errors, timeouts, locked files) and to leave deliberate blocks alone and report them.
- Do not show it a token budget, do not tell it to think less, and do not ask it to write out its reasoning.
- Ask for a final report that a reader who saw none of the work can follow, with what was measured and what was not.
- Effort `high` is the default and right for this work. Higher levels gain little for many more tokens.
