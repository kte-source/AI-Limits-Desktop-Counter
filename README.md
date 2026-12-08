# AI Limits Desktop Counter

A tiny always-on-top Windows widget that shows what is left of your AI subscription limits
(Claude Code, Codex, Antigravity, Grok, and any provider you add in a config file): the
5-hour and weekly windows as percent left, plus dollar amounts (spend, credits) where the
provider reports them. It lives in a screen corner, can be moved and resized, and has a
tray menu you can change by editing a JSON file.

![Look the widget is based on (demo data)](docs/reference/agenticos-limits-panel.png)

**Status:** planning. The app is not built yet; see the plan in [AGENTS.md](AGENTS.md).

- How it gets the data: [docs/limit-sources.md](docs/limit-sources.md). It only runs the
  official CLIs you are already logged into and never reads their login tokens.
- How to configure and mod it: [docs/configuration.md](docs/configuration.md).
- Visual spec: [docs/design.md](docs/design.md).

License: [MIT](LICENSE).
