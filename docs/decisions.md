# Decisions

Every section starts with its date: `## YYYY-MM-DD: <title>`. Newest at the bottom.

## 2026-12-08: A standalone widget that borrows AgenticOS's look and rules

The project is a small always-on-top widget for Windows with a tray icon, not a part of
AgenticOS. It reuses AgenticOS's limits panel design (`docs/design.md`) and its working
rules (`AGENTS.md`), adapted for a public repository. AgenticOS's code is private, so the
needed parts (tokens, meter CSS, CLI output formats) are written down in this repo instead
of linked.

## 2026-12-08: Tauri 2 + React + TypeScript, readers in Rust

Same frontend stack as AgenticOS, so the styles port directly; Tauri gives a small binary,
a tray, transparent always-on-top windows and an NSIS installer. The limit readers and the
scheduler live in the Rust backend, so the app needs no Node.js at run time and every
child process can be started hidden. Trade-off: the AgenticOS readers (Node) are ported,
not reused as code. Chosen by default in the planning session; the owner may change it
before stage 1 starts.

## 2026-12-08: Dollar amounts are shown when a source reports them

The one functional difference from AgenticOS, at the owner's request: next to the percent
windows, a provider card shows money (spend against a cap, or a credit balance). It is
shown only when the source reports it, in the source's currency, never estimated from
tokens. Which sources carry money is still unverified (see `docs/limit-sources.md`).

## 2026-12-08: Config files drive providers, tray menu, layout and themes

At the owner's request the widget must be easy for other people to adapt. Providers, the
tray menu, settings, layouts and themes are JSON files with shipped JSON Schemas
(`docs/configuration.md`). A generic `command` reader lets anyone add a provider without
code. Broken user files are skipped with a visible notice, never a crash.

## 2026-12-08: English only, including the UI

At the owner's request everything is in English: code, docs, config files and the UI.
Strings still live in one locale file, so a translation can be added later without
touching components.

## 2026-12-08: The public repository holds no personal data

Rule 1 in `AGENTS.md`. A pre-commit hook blocks keys, private e-mail addresses and Windows
user folders; screenshots and fixtures use demo or invented data only.

## 2026-12-08: MIT license

Chosen by the owner so that others may use, modify and share the widget with the
copyright notice kept. The copyright holder is the owner's GitHub login, not a personal
name, in line with the no-personal-data rule.
