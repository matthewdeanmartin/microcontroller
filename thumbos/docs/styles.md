# A short history of Shoji windows

Use **Style** across the top of Classic to change the current view. Each display chooses its own layout, even when two displays are connected to one board. Switching styles preserves the open directory, selection, unsubmitted search text, clipboard and transfer session. The controls run locally. There is no theme protocol and no firmware update.

| Native shortcut | Layout | Drive controls | Screenshot reference |
|---|---|---|---|
| Ctrl+1 | Full-width Executive, blue caption, yellow menu, coral footer | Special | [Windows 1.01](https://guidebookgallery.org/pics/gui/system/managers/filemanager/win101.png) |
| Ctrl+2 | Executive in a stippled frame, cyan menu and outlined window arrows | Special | [Windows 2.03](https://guidebookgallery.org/pics/gui/system/managers/filemanager/win203.png) |
| Ctrl+3 | File Manager, nested title bars, folder tree and toolbar | Disk | [Windows for Workgroups 3.11](https://guidebookgallery.org/pics/gui/system/managers/filemanager/win311fw.png) |
| Ctrl+4 | Original Classic with teal background, beveled controls and details list | Sidebar | [Windows 95](https://guidebookgallery.org/pics/gui/system/managers/filemanager/win95.png) |

The references are from [GUIdebook's File Manager gallery](https://guidebookgallery.org/screenshots/filemanager). The included screenshots show Shoji itself against a simulator fixture. The interfaces borrow period conventions while keeping readable scalable text. They do not emulate the historical operating systems. In Executive, directories appear in brackets and labels appear in uppercase. Opening, renaming and transferring use the actual stored name. Hover over an entry for the complete name and size. In 3.11, the tree follows the current path and shows folders from the visible page. File commands are under **File**.

Classic starts in the last style chosen on this PC, with 95 as the initial default. The preference lives at `%LOCALAPPDATA%\thumbOS\shoji-style.txt`. To override it for one launch in Git Bash use `SHOJI_THEME=3.11 make board` or `SHOJI_THEME=2 make run`. Choices are 1, 2, 3.11, 95, COW, Turbo and Commander. See the [DOS gallery and keyboard guide](dos.md) for Ctrl+5 through Ctrl+7.

Shoji Web has the four period styles and its original Web layout under the Style dropdown. Web keeps its own preference in browser storage per origin. The Web variants retain visible action buttons for small screens. The native keyboard shortcuts belong to Classic.

## Windows 1

![Shoji Executive in the 1 style](style-1.png)

## Windows 2

![Shoji Executive in the 2 style](style-2.png)

## Windows 3.11

![Shoji File Manager in the 3.11 style](style-3.11.png)

## Windows 95

![Shoji Classic in the 95 style](style-95.png)
