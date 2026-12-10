# Visual spec

The widget reuses the look of the "Subscription limits · what is left" panel of the
owner's AgenticOS dashboard. Reference (demo data only):

![AgenticOS limits panel](reference/agenticos-limits-panel.png)

AgenticOS's source is not public, so everything an implementer needs is written here.

## Principles

- **The bar shows what is LEFT**, not what is used. The big number is percent left.
- Dark glass on a near-black background, thin accent line on top of the panel, HUD corner
  markers, monospace upper-case labels, large tabular numbers.
- Each provider has its own color (`--flow-rgb`), used by its tile and its meters. The
  theme never changes provider colors.
- Status colors are fixed and never depend on the theme.
- Motion is subtle and can be calmed or switched off (`[data-motion="full|calm|off"]`).

## Tokens

```css
:root {
  --font-ui: "Space Grotesk Variable", "Segoe UI", system-ui, sans-serif;
  --font-mono: "JetBrains Mono Variable", "Cascadia Mono", Consolas, monospace;
  --fs-micro: 10.5px; --fs-small: 12px; --fs-body: 13.5px; --fs-title: 15px;
  --track-label: 0.14em;
  --s-1: 4px; --s-2: 8px; --s-3: 12px; --s-4: 16px; --s-5: 24px;
  --r-s: 6px; --r-m: 10px; --r-l: 16px;
  --ease: cubic-bezier(0.2, 0.7, 0.2, 1);
  --t-fast: 140ms; --t-mid: 280ms; --t-slow: 600ms;

  /* statuses: fixed */
  --st-good: #2fbf5f; --st-warn: #fab219; --st-serious: #ec835a; --st-critical: #ef5b5b;

  /* default provider colors (a provider config may override its own) */
  --series-claude-rgb: 217, 89, 38;   /* Anthropic */
  --series-openai-rgb: 25, 158, 112;  /* OpenAI */
  --series-gemini-rgb: 57, 135, 229;  /* Google */
  --series-grok-rgb: 245, 166, 35;    /* xAI */
  --series-local-rgb: 144, 133, 233;
  --series-cursor-rgb: 56, 189, 248;
}

/* themes: the default is "reactor" */
[data-theme="reactor"]  { --bg-0:#04070c; --bg-1:#08101a; --panel-rgb:13,22,33; --accent-rgb:86,212,255;  --accent-3-rgb:150,128,255; --text-1:#e8f2f9; --text-2:#a3b6c6; --text-3:#71869a; }
[data-theme="amber"]    { --bg-0:#080604; --bg-1:#120d08; --panel-rgb:26,19,12; --accent-rgb:255,180,84; --accent-3-rgb:255,107,139; --text-1:#f7eee2; --text-2:#c2b29f; --text-3:#8f8070; }
[data-theme="aurora"]   { --bg-0:#060512; --bg-1:#0c0a20; --panel-rgb:19,16,40; --accent-rgb:169,149,255; --accent-3-rgb:255,122,217; --text-1:#eeecfb; --text-2:#b0abc9; --text-3:#7f7a9c; }
[data-theme="crimson"]  { --bg-0:#090506; --bg-1:#14090c; --panel-rgb:27,14,18; --accent-rgb:255,93,115; --accent-3-rgb:176,123,255; --text-1:#f8ecee; --text-2:#c5adb2; --text-3:#927a80; }
[data-theme="graphite"] { --bg-0:#060708; --bg-1:#0d0f11; --panel-rgb:19,22,25; --accent-rgb:226,235,245; --accent-3-rgb:143,184,255; --text-1:#eef1f4; --text-2:#aab2ba; --text-3:#79828b; }

:root {
  --line: rgba(var(--accent-rgb), 0.14);
  --line-strong: rgba(var(--accent-rgb), 0.34);
  --line-neutral: rgba(255, 255, 255, 0.07);
  --panel: linear-gradient(180deg, rgba(var(--panel-rgb), 0.78), rgba(var(--panel-rgb), 0.56));
}
```

Themes are also loadable from config (`themes/*.json`, see `docs/configuration.md`); the
five above are the built-in ones.

## Anatomy of a provider card

```
[AN]  Anthropic            ↻        tile 32×32, radius 9, mono 11px bold, gradient of --flow-rgb, glow
      Max plan                      name (--fs-title) + note (--fs-small, --text-3)
5 H WINDOW            38 % left     label: mono, --fs-micro, upper case, --track-label, --text-2
████████░░░░░░░░░░░░░░░░░░          plasma meter, 14px high (see below)
62% used          resets in 2 h 14 min   foot: 11px, --text-3; "⚠ Running out" in --st-warn when left ≤ 15%
WEEK                  59 % left
█████████████░░░░░░░░░░░░░
41% used          resets in 3 d 6 h
$ EXTRA USAGE      $12.40 left      NEW vs AgenticOS: money row, only when the source reports it
spent $7.60 of $20.00   resets 1 Jan
```

- **Money row (new):** same anatomy as a window row. The big value is the amount left
  (`$12.40` with `left` small), the meter shows left / limit, the foot says
  `spent $7.60 of $20.00` and the reset or period end. A balance without a limit (prepaid
  credits) shows only the amount and no meter. Currency comes from the source, formatted
  with the user's locale; no conversion.
- A failed refresh shows one line under the header: `⚠ <short reason>` in `--st-warn`
  (11px), with the last good values kept below and the time of the last success.
- No data: the card shows the provider name and "no data yet" instead of made-up bars.

## Plasma meter

```css
.plasma {
  position: relative; height: 14px; border-radius: 99px; overflow: hidden;
  background: rgba(0, 0, 0, 0.45);
  box-shadow: inset 0 0 0 1px var(--line-neutral), inset 0 2px 6px rgba(0, 0, 0, 0.6);
}
.plasma span {
  display: block; height: 100%; border-radius: 99px;
  background:
    repeating-linear-gradient(105deg, transparent 0 13px, rgba(255,255,255,.2) 13px 15px, transparent 15px 31px),
    radial-gradient(60px 20px at 100% 50%, rgba(255,255,255,.85), transparent 70%),
    linear-gradient(90deg, rgba(var(--flow-rgb), .35), rgb(var(--flow-rgb)));
  background-size: 62px 100%, 100% 100%, 100% 100%;
  box-shadow: 0 0 18px rgba(var(--flow-rgb), .7);
  transform-origin: left;
  animation: grow 1100ms var(--ease) backwards 250ms, plasma-flow 1.6s linear infinite;
}
[data-motion="calm"] .plasma span { animation-duration: 1100ms, 4.5s; }
[data-motion="off"]  .plasma span { animation: none; }
@keyframes grow { from { transform: scaleX(0); } }
@keyframes plasma-flow { to { background-position: 62px 0, 0 0, 0 0; } }
```

Provider tile:

```css
.tile {
  display: grid; place-items: center; width: 32px; height: 32px; border-radius: 9px;
  font: 700 11px var(--font-mono); letter-spacing: .04em; color: #fff;
  background: linear-gradient(140deg, rgb(var(--flow-rgb)), rgba(var(--flow-rgb), .55));
  box-shadow: inset 0 1px 0 rgba(255,255,255,.35), 0 0 18px rgba(var(--flow-rgb), .45);
}
```

Panel frame: 1px `--line` border, radius `--r-m`, background
`linear-gradient(90deg, rgba(var(--accent-rgb),.75), rgba(var(--accent-3-rgb),.6) 45%, transparent 80%) top left / 100% 1px no-repeat, var(--panel)`,
and 10×10 corner markers (`::before` top-left, `::after` bottom-right, 1px
`--line-strong`, two sides each).

## Widget layouts

The window is small and sits in a corner, so the card is condensed. Layouts are config
(`layout` in `settings.json`), the app ships two (a `cards` layout with the full card
above was removed on 2026-12-09 at the owner's request):

- **compact** (default): per provider a line with the tile (22px), the name and the plan,
  then one line per window: its short name in a fixed column ("5h", "Week", or the label
  the source gives), a plasma bar (14px) with the time to reset written inside it
  (`↻ 2h 14m`, mono 9.5px, dark text shadow) and the percent left; then the dollar amount
  if any. The full reset text is on hover (tooltip).
- **Reset soon:** a 5h window resetting within an hour, or a weekly one within a day,
  shows its countdown in the accent color (undocked inside the meter, docked above it).
- **Docked bar:** per window its short name, the percent left and a short meter sitting
  low, with the time to reset above it in mono 9px `--text-3` (`4h 02m`).
- **minimal**: tile, name and per window its short name and the number, no bars. The
  numbers wrap under the name, and among themselves, when the row is too narrow. An
  extra model group (a window labelled `<group> · <window>`, such as Antigravity's
  "Claude and GPT models") gets its own line under the row: the group's name in muted
  foot text, then its windows with short names. In compact the group's name heads its
  meters; on the docked bar the group's windows are a block of their own, named with the
  group's initials ("CG 5h").

Every number carries the name of its window, so two percentages are never ambiguous.
The tile and name are a button: it opens settings at that provider's setup steps.

Resizing the window scales the content (`--scale`, 0.75–2.0); below a minimum width the
layout falls back to minimal. The background is the panel glass with adjustable opacity
(config `opacity`, 0.4–1.0); the starry background of AgenticOS is not used in the widget.

A thin header row (drag handle) shows the last refresh time and a ↻ button; it can be
hidden in config (`showHeader: false`), then the whole widget is the drag handle.

The panel sits 8px inside the transparent window. That border holds the resize handles:
edges 12px thick (8px outside the panel, 4px over its edge), corners 18×18px, each with
the matching resize cursor and a faint accent highlight on hover. Scrollbars are thin, an
accent-colored thumb on a transparent track (`--scroll-thumb` tokens). Right-click opens
the tray menu.

## States to screenshot (stage 1 and later)

compact and minimal layouts; one provider running out (≤ 15%); a failed refresh;
no data; a money row with and without a limit; each built-in theme; the settings window.
