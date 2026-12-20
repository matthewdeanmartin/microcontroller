# Shoji Classic in text mode

Open **DOS** in the Windows toolbar. In any DOS layout, **Style** takes you back to the other six layouts. Switching keeps the live Shoji session. These screenshots show the Windows simulator with a sample directory.

## Ctrl+5 · COW

A single list in the style of MS-DOS Editor and QBasic leaves space for a selected item, free space and a disk usage bar. Click the Details panel for drive commands.

![COW at 80 by 25](dos-COW.png)

## Ctrl+6 · Turbo

The [Turbo Vision](https://bitsavers.trailing-edge.com/pdf/borland/turbo_pascal/Turbo_Pascal_Version_6.0_Turbo_Vision_1990.pdf) influence shows in the textured desktop, drop shadows and inspector. The green square opens File and the up arrow navigates to the parent folder. [See the taller 80×50 layout](dos-Turbo-80x50.png).

![Turbo at 80 by 25](dos-Turbo.png)

## Ctrl+7 · Commander

Norton Commander inspired the twin directory panes. Norton Desktop for DOS was a separate graphical desktop and utility suite reviewed in [PC World, July 1992](https://vintageapple.org/pcworld/pdf/PC_World_9207_July_1992.pdf#page=142).

![Commander at 80 by 25](dos-Commander.png)

Both panes begin in the same directory on S:. Open a destination folder in one, press **Tab** to switch to the other, then select a file. **F5** copies and **F6** moves after confirmation. Folders support move only. These operations replace the session clipboard. Use **Edit** for ordinary clipboard operations. The inactive pane is a snapshot that refreshes when you activate it or transfer into it. [See the wider 132×43 layout](dos-Commander-132x43.png).

## Using the desktop

| Control | Action |
|---|---|
| Arrows, Home, End, PgUp, PgDn, mouse wheel | Move within a list. Use View for explicit page changes. |
| Enter or double-click, Backspace | Open a folder or text preview, go up |
| Space | Inspect the full path, name and byte count |
| F1, F2, F3, F4 | Help, refresh, open, rename |
| F5, F6 in COW and Turbo | Copy, paste |
| F7, F8, F9 | Create folder, trash or restore, filter by name |
| F10 or Alt + menu initial | Navigate menus with arrows and Enter. Esc closes a popup. |
| Drive | Browse S: or Trash, scan usage, change write protection, eject or mount |
| File | Import and export via Windows file pickers, open Shoji Web |
| Ctrl+1 through Ctrl+4 | Return to the [Windows layouts](styles.md) |

From Git Bash in `thumbos`, launch with a one-time override.

```bash
SHOJI_THEME=Commander SHOJI_GRID=80x25 make board
SHOJI_THEME=Turbo SHOJI_GRID=Auto make run
```

**Grid** offers **80×25**, **80×50**, **132×43** and **Auto**. The first three keep the cell count fixed when resized. Auto derives the number of cells from the window, bounded between 80×25 and 240×100. The initial grid is 80×25. Classic remembers a single grid preference in `%LOCALAPPDATA%\thumbOS\grid.txt` across all three layouts.

## Keeping rich applications manageable

The board supplies lists, actions, paths and status through the existing Shoji protocol. Only Classic knows about character cells. Shoji Web stays independent. There is no terminal emulator, Windows Terminal dependency, extra firmware or per-resolution app implementation.

- [Grid](../src/bin/shoji-server/dos/grid.rs) owns cells, colors, hit regions and bitmap rendering. Grid presets supply geometry. Mouse coordinates map to the same cells that painted the controls.
- [Layout](../src/bin/shoji-server/dos/layout.rs) reserves the menu, status and function rows first. Each shell allocates the remaining space to the same list component. Panes narrower than 51 cells omit Type. Lists scroll around the selection, long names get an ellipsis, and previews wrap and scroll. Space exposes details without adding another permanent column.
- [Input](../src/bin/shoji-server/dos.rs) maps keys and clicks to the same commands. One shared menu and dialog implementation handles search, confirmation, errors and previews. An inline native text field handles editing.
- [Commander navigation](../src/bin/shoji-server/worker.rs) uses one live connection. The worker resolves the saved directory from the root, restores its filter and page, and checks its path before pasting. If the destination disappears, it stops and resets the other pane. A transfer uses multiple protocol commands, so it is not atomic. The worker never replays a write after disconnection.

For a future app, decide what the user needs to see at 80×25 first. Keep the current selection and primary action visible, put secondary detail behind a command, and let wider panes add information. The shared grid handles font choice and scaling.

## Font source

Classic embeds the single-cell glyphs from the public-domain [Unscii](https://viznut.fi/unscii/) variants [unscii-8.hex](https://viznut.fi/unscii/unscii-8.hex) and [unscii-16.hex](https://viznut.fi/unscii/unscii-16.hex). The Full variant is excluded. The renderer uses a 16-color VGA palette and Unicode line drawing. A missing glyph displays as `?`. Commands retain the original stored name.
