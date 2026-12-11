---
title: Use isoboard from the menu bar or system tray
description: The isoboard icon in the macOS menu bar or the Windows system tray shows capture status and opens a menu to capture a region, open the window, copy recent results or quit.
sidebar:
  label: Menu bar and tray
  order: 7
---

isoboard lives in the menu bar on macOS and in the system tray on Windows. Click its icon to open the settings window. Open its menu to start a capture, copy one of your five most recent results or quit. The icon animates while isoboard processes a capture, and its tooltip and status row show what is happening.

## How do I open the isoboard menu?

- Click the isoboard icon to open and focus the isoboard window.
- Right-click the icon to open the menu.

The window shortcut also opens and focuses the window. It is **⌘ Cmd** + **⌥ Option** + **Z** on macOS and **Ctrl** + **Alt** + **Z** on Windows by default. Closing the window hides it and keeps isoboard running. To quit, use **Quit isoboard** in the menu.

<!-- os:windows -->
On Windows, the icon sits in the system tray at the right end of the taskbar. It is white on a dark taskbar and black on a light one, and it follows when you change the taskbar theme. Windows may keep it under the **^** arrow with the hidden icons. Drag it from there onto the taskbar to keep it in view. While the settings window is open, it also has a button on the taskbar.

<!-- os:macos -->
![The isoboard menu bar menu showing the Copied to clipboard status row, Capture region, Capture with profile, Open isoboard, History and Quit isoboard.](../../../assets/screenshots/menu-bar.png)

## What does each menu item do?

The menu has the same items on macOS and Windows.

| Item | What it does |
|---|---|
| Status row (top, greyed out) | Shows the latest capture status. See the table below. |
| **Capture region** | Starts a capture with the active Profile. Shows your capture shortcut. Disabled while a capture runs or setup is incomplete. |
| **Capture with profile** | A submenu of your Profiles. Select one to capture with it once. The active Profile, marked with a checkmark, stays the same. |
| **Open isoboard** | Opens and focuses the isoboard window. Shows the window shortcut. |
| **History** | A submenu of your five most recent successful results. Select one to copy it back to the clipboard. |
| **View all history** | Opens the **History** tab, including failed attempts. |
| **Quit isoboard** | Quits isoboard. |

Each **History** entry shows its capture time, with a date if it was captured before today, and the start of its text. Failed and pending captures do not appear here. See [History](../history/).

A Profile in **Capture with profile** is greyed out until it is ready, for example while its model is missing or its provider is not connected. To change the active Profile, use the isoboard window. See [set up Profiles](../profiles/).

## What do the status messages mean?

The status row and the icon's tooltip use the same words:

| Status | Meaning |
|---|---|
| No capture in progress | isoboard is ready |
| Select a region | Waiting for you to drag over the screen |
| Downloading model · 42% | A local model is downloading, with its progress |
| Loading model | A local model is starting |
| Processing image | The model is working |
| Copied to clipboard | The result is ready to paste |
| Capture cancelled | You cancelled the capture |
| Screen access needed | Screen Recording permission is missing. This happens only on macOS. See [permissions](../../getting-started/permissions/). |
| Provider failed | The AI provider returned an error. See [fix AI provider errors](../../troubleshooting/provider-errors/). |
| Clipboard failed | isoboard could not write to the clipboard |
| Capture failed | Another capture error. Open **History** for the message. |

The icon animates while a capture is processing and stays plain otherwise. Click the capture overlay, or open **View all history**, to see the details of a failure.

## How do I start isoboard automatically?

Turn on **Launch at login** in the **Settings** tab → **General**. isoboard then starts in the menu bar or system tray with its window hidden. See launch at login on [macOS](../../getting-started/permissions/#launch-at-login-on-macos) or [Windows](../../getting-started/permissions/#launch-at-login-on-windows).

## Frequently asked questions

**Why is Capture region greyed out?**

A capture is running, or setup is incomplete. Check the footer in the isoboard window for **Setup incomplete**, **Screen access required**, **Profile needs attention** or **Shortcut unavailable**. See [capture and permission problems](../../troubleshooting/capture-and-permissions/).

**I closed the window. Is isoboard still running?**

Yes. Closing the window hides it. The menu bar or system tray icon stays, and your shortcuts keep working. Choose **Quit isoboard** to stop it.

<!-- os:windows -->
On Windows, the first time you close the window, a notification says that isoboard is still running and that you can open it again from its icon in the system tray. It appears once, and only if notifications are allowed.

**What happens if I open isoboard again on Windows while it is running?**

<!-- os:windows -->
The settings window of the running isoboard opens. Windows does not start a second copy.

**I cannot find the isoboard icon on Windows.**

<!-- os:windows -->
Select the **^** arrow near the clock to show hidden icons. Drag the isoboard icon onto the taskbar to keep it there. If isoboard is not running, open it from the **Start** menu.

## Related

- [Capture part of your screen](../capture/)
- [History](../history/)
- [Grant permissions](../../getting-started/permissions/)
