---
title: Paste results into Word, Docs and other apps
description: Learn how isoboard results paste into Word, Excel, Google Docs, slides and note apps, which apps support rich content, and how to paste plain text.
sidebar:
  label: Paste results
  order: 3
---

isoboard copies each result to your clipboard as rich content, the same kind of formatted content you get when you copy from a web page or a document. How much of it survives depends on the app you paste into. Word and Google Docs keep almost everything, slide apps keep the content but need some rearranging, and some apps keep only the text.

## What is rich clipboard content?

When you copy something formatted, your device keeps more than one version of it on the clipboard: a rich version with styling, tables and images, and a plain-text version. The app you paste into picks the richest version it understands.

isoboard puts both versions on the clipboard:

| Version | What it contains | Used by |
|---|---|---|
| Rich content | Text with styling, tables and images | Apps that accept formatted content, such as word processors, spreadsheets and many note apps |
| Plain text | The same text without styling. Table cells are separated by spaces and rows by line breaks. | Apps and fields that accept only text, such as terminals, search boxes and some chat apps |

Not every app supports rich content, and the ones that do support it to different degrees. One app may keep tables and images but drop colors, and another may keep everything but need some rearranging.

## Which apps support isoboard results?

These are the apps tested so far. This table is a work in progress and will grow as more apps are tested.

<!-- os:macos -->
The results below were tested on macOS. TextEdit and the Apple apps are available only on macOS.

<!-- os:windows -->
<!-- TODO(windows): the apps in this table have not been tested on Windows yet. Test the cross-platform apps there and note any differences. -->
On Windows, the same app can paste differently than it does on macOS.

| App | Text styling | Tables | Images | Notes |
|---|:---:|:---:|:---:|---|
| Microsoft Word | ✅ | ✅ | ✅ | |
| TextEdit | ✅ | ✅ | ✅ | |
| Microsoft Excel | 🟡 | 🟡 | ✅ | Tables paste into cells, but merged cells are split and the cells after them shift. Lists lose their numbers and bullets. Borders, cell colors and alignment are not kept. Images float over the cells. |
| Google Docs | ✅ | ✅ | ✅ | |
| Google Sheets | 🟡 | ✅ | ❌ | Tables paste cleanly into cells. When text and a table are pasted together, formatting from one line can spread into the lines below. Images are not pasted. |
| Microsoft PowerPoint | ✅ | ✅ | ✅ | For the best result, paste with **Keep Source Formatting** from the Paste menu. Text, tables and images arrive as separate objects that you need to move and resize. Font sizes are not kept. |
| Google Slides | ✅ | ✅ | ✅ | Text, tables and images arrive as separate objects that you need to move and resize. Images inside table cells are dropped. |
| Notion | 🟡 | 🟡 | ❌ | Text colors are lost. Tables become a Notion database, and merged cells are split. Images are not pasted. |
| Apple Notes | ✅ | 🟡 | ✅ | For the best result, choose **Edit → Paste and Retain Style**. Merged table cells are split, and images inside table cells are dropped. Highlight and cell colors are not kept. |
| Apple Pages | ✅ | ✅ | ✅ | Quotes are squeezed into a very narrow column. Table borders turn light gray, and a cell's text can be cut off until you resize the row. |
| Apple Numbers | 🟡 | 🟡 | 🟡 | Select a cell before pasting; pasting into a cell you are editing puts everything in that one cell. Tables paste into cells, but cells that span columns are split. Text pasted with a table is split into many rows, and images shrink to fit a cell. |
| Apple Keynote | ✅ | ✅ | ✅ | Text, tables and images arrive as separate objects that you need to move and resize. |
| Freeform | 🟡 | 🟡 | ✅ | Text, tables and images arrive as separate objects that you need to move and resize. List numbers and bullets appear twice, and merged table cells are split. |
| Gmail | ✅ | ✅ | ✅ | |
| Apple Mail | ✅ | ✅ | ✅ | |
| Microsoft Outlook | ✅ | ✅ | ✅ | |
| Thunderbird | ✅ | ✅ | ✅ | |
| Microsoft OneNote | ✅ | ✅ | ✅ | Code loses its monospaced font, and font sizes and centering are not kept. |
| ONLYOFFICE | ✅ | ✅ | ✅ | Font sizes are not kept, and a code block can join the paragraph before it. |
| LibreOffice Writer | ✅ | ✅ | ✅ | |
| LibreOffice Calc | 🟡 | 🟡 | ❌ | Each paragraph lands in its own row. Headings and merged table cells are kept. Bold, italic, colors, list numbers and bullets are lost. Images are not pasted. |
| LibreOffice Impress | 🟡 | ❌ | ❌ | Pasting a result that contains a table makes LibreOffice quit. Without a table, the text arrives in one text box that runs off the slide, with only headings kept. Images are not pasted. |
| Slack | 🟡 | ❌ | ❌ | Bold, italic, lists, quotes and code are kept. Headings become plain text and colors are lost. Tables turn into one line with the cells run together, and images are not pasted. |
| WordPress | 🟡 | 🟡 | ✅ | Text colors and underline are lost, also inside tables. Images are uploaded to the media library. |
| Evernote | ✅ | ✅ | ✅ | Highlights, cell colors and font sizes are not kept. |
| Confluence | 🟡 | 🟡 | ❌ | Text colors are lost. Tables keep merged cells and cell colors. Images are not pasted. |
| Obsidian | 🟡 | 🟡 | ✅ | Pastes as Markdown, so colors and underline are lost. Merged table cells are split and the cells after them shift. Images are stored inside the note as data rather than as attachments. |
| Bear | 🟡 | 🟡 | ✅ | Colors are lost, and code blocks become large bold text. Tables paste as Bear tables, but a table with merged cells turns into text with "\|" between the cells. |
| Canva Docs | ✅ | ✅ | ✅ | Paste below the title line. Monospaced text and font sizes are not kept, and cell colors are lost. |
| Canva designs | ❌ | ❌ | ❌ | Presentations and other designs accept only plain text. Use a Canva Doc instead. |

✅ Works · 🟡 Partly works · ❌ Does not work

✅ means the essentials come through and the result is ready to use. The Notes column lists smaller differences, such as font sizes or cell colors. 🟡 means something important is lost, such as list numbers or merged table cells, and you may need to fix it by hand.

Is your app missing, or does it behave differently? [Tell us on GitHub](../../community/feedback/) so the table can include it.

## What formatting is kept when I paste?

isoboard keeps the structure a model reads from your capture, then cleans it so it is safe to paste. The destination app then keeps what it supports and ignores the rest.

| Content | What isoboard keeps |
|---|---|
| Text | Headings, paragraphs, bold, italic and other emphasis, lists, quotes and code |
| Tables | Rows, columns and merged cells. Borders are kept where the capture shows them. |
| Colors | Text and background colors, if **Colors** is on in the [Profile](../profiles/) |
| Layout | Alignment, font size and indentation |
| Images | Photos and figures in the capture, cropped and added to the result, if **Images** is on |

The plain-text version has no Markdown symbols or table borders.

## How do I paste only the text?

1. Open [History](../history/) in the isoboard window.
2. Select the entry, then open the menu next to its copy button.
3. Choose **Copy as plain text**.
4. Paste into the destination.

You can also use your destination app's own paste-as-plain-text option, if it has one. The copy button itself, **Copy result**, restores the rich result.

## How do I paste a result again?

Open [History](../history/) and select **Copy result** on the entry, or choose it from the **History** submenu of the menu bar or system tray menu. isoboard does not run the model again. You can also change **Tables**, **Colors** and **Images** on the entry before you copy it.

## Why did my table paste as text?

The destination app accepts only plain text, or it kept only the text from the rich content. Paste into an app that accepts formatted content, such as Word or Google Docs. Check **Tables** in the [Profile](../profiles/). When it is off, isoboard intentionally writes table rows as lines of text with spaces between cells.

## Why are the images missing?

**Images** may be off in the Profile, or the capture contained no figures large enough to keep. Very small images are left out. Some apps also drop embedded images when they paste. See [set up Profiles](../profiles/).

## Frequently asked questions

**How do I get the best results in Microsoft Word?**

Paste as usual. Word keeps the formatting of pasted content by default, so styling, colors, tables and images all come through. If a result looks plain, select the **Paste Options** button that appears next to the pasted content and check that **Keep Source Formatting** is chosen. Word's other paste options can drop colors, table styling or images.

**Can I paste a table into Excel or Google Sheets?**

Yes. In both, the table pastes into cells. Google Sheets keeps merged cells, borders and cell colors. Excel does not. If **Tables** is off in the Profile, the table pastes as lines of text instead.

**Does isoboard produce Markdown?**

No. The result is formatted content plus plain text. Editors that convert pasted formatting to Markdown, such as some note-taking apps, can do so. Plain text contains no Markdown symbols.

**Why does the pasted result look different from the capture?**

isoboard recreates the content, so fonts and spacing follow the destination app. Colors, alignment and sizes are kept where the app supports them.

## Related

- [Capture part of your screen](../capture/)
- [History](../history/)
- [Set up Profiles](../profiles/)
