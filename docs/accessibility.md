# Accessibility and keyboard use

Rusty Requester draws its own interface with `egui`, so it gets no native
widgets and no browser accessibility layer. This page lists what works from
the keyboard, how to run the main workflows without a mouse, and where egui
still sets the limits.

Shortcuts are written with **Cmd**. Use **Ctrl** on Linux and Windows.

## Basics

- **Tab** and **Shift+Tab** move focus between controls. The focused control
  has a 1px accent ring, including icon buttons, tabs and list rows.
- **Space** or **Enter** activates the focused button, tab or row.
- **Esc** closes the open dialog, palette, popup menu, find bar or inline
  rename. The only exception is the "Updating" dialog, which stays open until
  the update finishes.
- Opening a dialog takes focus away from the field behind it, so typing
  cannot edit the request under the backdrop. Tab stays inside the dialog.
  Closing it puts focus back where it was.

## Critical workflows

| Workflow | Keyboard path |
|---|---|
| Send a request | **Cmd+N** for a new request, **Cmd+L** to focus the URL bar, type the URL, then **Enter**. **Cmd+Enter** sends from anywhere. |
| Switch tabs | **Ctrl+Tab** and **Ctrl+Shift+Tab** step through open tabs on every platform. **Cmd+P** jumps to any saved request by name. With nothing focused, **Up** and **Down** step through the sidebar list. |
| Edit params, headers, body | **Cmd+L** into the URL bar, then **Tab** on to the section tabs (Params, Headers, Body, Auth, and so on). **Space** opens a section; **Tab** moves into its table or editor. |
| Pick an environment | **Cmd+Shift+P**, type `env`, choose **Switch to next environment**. Each run moves to the next one, wrapping through "No environment", and a toast names the one now active. |
| Run the collection runner | **Cmd+Shift+P**, type `runner`, choose **Collection Runner…**. Inside, **Tab** reaches the scope, data rows and **Run**. **Esc** closes it. |
| Rename, duplicate, save | **F2** renames the active request, **Cmd+D** duplicates the tab, **Cmd+S** saves it. |

The actions palette (**Cmd+Shift+P**) lists every app action, so anything
without its own shortcut is a few keystrokes away there.

## Contrast

Every theme (Dark, Light, Postman) meets WCAG AA. Text, muted text, status
and method colours reach 4.5:1 on every surface they are drawn on, placeholder
text reaches it on input fills, and the accent used for focus rings, the caret
and selection bars reaches 3:1. Two tests enforce this, so a palette change
that breaks it fails CI:

- `text_and_controls_meet_wcag_aa_on_every_theme` in `src/theme.rs`
- `highlight_colours_meet_wcag_aa_on_code_surfaces` in `src/snippet.rs`

## Screen readers

The app is built with eframe's `accesskit` feature, so egui publishes an
accessibility tree. Icon-only controls (close, delete, add, fold, the row
toggles) are named after their tooltip rather than read as a glyph, and list
rows are named after their label. This has not been tested with VoiceOver or
Orca, so treat it as a best effort.

## Known limits

- **Tab order is drawing order.** egui has no way to set it, and the sidebar
  is drawn first, so tabbing from nothing walks the whole sidebar before the
  editor. Use **Cmd+L** (URL bar), **Cmd+K** (sidebar search) or **Cmd+P**
  to jump.
- **Drag and drop is mouse only.** Reordering tabs, sidebar requests and table
  rows has no keyboard equivalent.
- **Context menus need a right-click.** The main entries have other routes
  (F2, Cmd+D, Cmd+W, and **Toggle pin tab** in the actions palette), and a
  folder's **⋯** button opens its menu with **Space**, but deleting a single
  request is only in its right-click menu.
- **Dropdowns are basic.** A focused dropdown such as the method or the
  environment picker opens with **Space**, but egui does not move through its
  options or menu entries with the arrow keys.
- **Three macOS shortcuts live only in the native menu bar**: **Cmd+,**
  (Preferences), **Cmd+O** (Import) and **Shift+Cmd+C** (code snippet panel).
  On Linux, use the actions palette.
