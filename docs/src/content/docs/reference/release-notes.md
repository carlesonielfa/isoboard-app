---
title: isoboard release notes
description: What changed in each isoboard release, from 1.0.0 to the current 1.3.0, and how to check your installed version and update.
sidebar:
  label: Release notes
  order: 5
---

The current release is **isoboard 1.3.0**. The **Settings** tab → **About** shows your installed **Version**, and **What's new** there lists these same notes. To update, see [install isoboard](../../getting-started/install/#how-do-i-update-isoboard).

## 1.3.0

- List providers you haven't set up yet in a Profile's provider menu. Choose **Configure** next to one to open it on the Providers tab.
- Keep a manual model ID in the Model field when you click it, so you can edit it instead of typing it again. Choose **Use “…”** in the list to save any ID you type.
- Show the History preview reliably when you click through entries quickly, instead of sometimes leaving it blank.
- Keep the saved API key of an OpenAI-compatible provider when you change its endpoint, instead of removing it.
- Rename the **Results** History filter to **Succeeded**.
- Show a search icon in the History search field.

## 1.2.1

- Place the window buttons and the isoboard wordmark correctly on macOS 26, and stop the wordmark jumping while you resize the window.

## 1.2.0

- Keep your comments and layout in `config.toml` when you change settings in the app.
- Keep settings from a newer isoboard in `config.toml` instead of rejecting the file, and list them under **Configuration file**.
- Keep Profiles saved by a newer isoboard in `config.toml` instead of failing to load. They stay hidden, with their shortcuts off, and are listed under **Configuration file**. Their names and shortcuts stay reserved, and the error says so if you try to reuse one.
- Open settings saved by a newer isoboard read-only instead of falling back to the defaults.
- Offer newer models for your Profiles. A Profile changes only when you choose **Update**, and **Keep both** saves a copy on the current model.
- Mark things that need you with a **!**: Profiles with a newer model, and an app update ready to install. Point at a **!** to see why, and click it to go straight there. When an update is ready, the menu bar icon shows a dot and its tooltip names the version.
- Extend the commercial evaluation from 7 to 14 days. Evaluations already started get the extra days too.
- Use tighter corners on small buttons to match the isoboard brand.

## 1.1.0

- Add an Examples gallery to Additional Rules with ready-made rules you can add in one click.
- Frame the menu bar icon with capture brackets while you select a region.
- Show the commercial license price per user on the license setup screen.
- Show a saved API key as dots, with a button to remove it after confirmation.
- Update the default OpenAI and Gemini models for new starting Profiles.

## 1.0.1

- Restore the icons next to the items in the menu bar menu.
- Add a Documentation link in Settings and info buttons that open the relevant docs section.
- Redesign personal or commercial setup choice.
- Show the History layout when it is empty, with a prompt to start your first capture.
- Explain with a tooltip why some options can't be turned on for a saved result.
- Hide OCR-only models such as isOCR from the Additional Rules model picker.
- Hide the model picker's info button while nothing is selected or while searching.
- Name the profile created by setup "isOCR - default".
- Update the background gradient horizontal.

## 1.0.0

- First public release, signed with a Developer ID certificate and notarized by Apple.

## Related

- [Install isoboard](../../getting-started/install/)
- [Frequently asked questions](../faq/)
