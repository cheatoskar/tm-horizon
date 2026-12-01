# Launcher look 0.5.6: clean, calm, one thing at a time

What I want every page of the launcher to look and feel like from 0.5.6 on. The game page with tabs
(`src/pages/GamePage.tsx`, `src/styles-glass.css`) is the reference. Mockups: the "Launcher UI Rework" canvas
(mod install dialog, Horizon install dialog, checkboxes, game page A, Play button).

## The feeling

Modern launcher (Modrinth, Steam library): dark, a touch of glass, calm. Someone who opens a page sees at once
where things are and what the main action is. Nothing is "slapped on": every element sits on the same grid,
lines up with its neighbours and has room around it.

## Rules

1. **One thing at a time.** A page shows what most people need most of the time. The rest goes into a tab, a
   sub navigation, a folded row, a modal or a "More" menu. A page that scrolls more than about two screens is
   too much: split it.
2. **No cards in cards.** A card (`.panel`) holds rows, not other bordered boxes. Inside a card, group with
   space, a thin divider (`border-top: 1px solid var(--line)`) or a small uppercase label.
3. **Accent only where it means something.** The accent colour marks the main action of the page (Play,
   Install, Save), the selected tab or item, and switches that are on. No orange outlines around cards that are
   not selected, no orange text for plain information.
4. **Short text.** Titles are one to three words. Under a title at most one short line. Explanations go into a
   tooltip (`title=`) or an info icon. Never the same fact twice on one screen. No "AI-sounding" sentences
   (see the plain-UI rules in `docs/brand`).
5. **One control height per row.** Buttons, selects, segmented controls and icon buttons in one row have the
   same height (36 px in card heads and toolbars of a card, 40 px in page toolbars, 52 to 56 px only for the
   hero's Play). Use `ctl-bar` / `ctl-bar sm` or a head class from `styles-controls.css`; never let a lone icon
   button be smaller or larger than the segmented control next to it.
6. **Setting rows.** A setting is one row: label (and at most one dim line) on the left, its control on the
   right, vertically centred, min height 48 px, rows separated by a thin divider. Never a control on its own line
   under a paragraph.
7. **Spacing.** 8 px grid: 8 / 12 / 16 / 20 / 24 / 32. Card padding 20 to 22 px, gap between cards 18 to 24 px,
   page side padding 26 px. Text never touches a border.
8. **Apply / Undo.** One action row per card at the bottom right, or apply on change (with Undo in a toast) when
   the change is safe and quick. Not an Apply/Undo pair under every block.
9. **Native controls are drawn.** Checkboxes (`styles-checkbox.css`), switches (`Toggle`), selects (`.select`
   wrapper or a styled `<select>`), range sliders: never the browser default look.
10. **Empty states** are one short line and, when there is one, the button that fixes it.
11. **Alignment.** Things in one row share a centre line; text baselines line up; icons are 16 px in rows,
    18 px in buttons. Check it in a screenshot, do not guess.

## How to check

Every change is checked in screenshots, at 1440 px and 1920 px width:

```
cd apps/launcher
npx vite build
npx vite preview --port <port> --strictPort      (in the background)
HUB_URL=http://localhost:<port>/ node tools/shoot-056.mjs <outDir> <suffix> [filter...]
```

`tools/shoot-056.mjs` runs the app with a fake native backend (nothing is written) and saves full-page shots of
every page and of the game page tabs. Open the PNGs and look at: margins, alignment of controls in one row, text
that wraps badly, cards that are much taller than their neighbours, empty space, anything orange that is not an
action or a selection.
