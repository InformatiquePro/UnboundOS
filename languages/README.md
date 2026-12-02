# Translations

Every piece of text LibreCalc shows is in this folder, one file per language.

Each file has one section per app (`calculation`, `clock`, `elements`, `home`,
`redox`, `settings`), plus two shared ones: `ui`, for the dialogs the system
shows on its own (such as when an app crashes), and `chemistry`, for the element
names that Elements and Redox both use. Each app section starts with
`app_name`, the app's name on the home screen.

## Translating

Edit the values, never the keys:

```json
"clock": {
  "app_name": "Klok",
  "stopwatch": "Stopwatch"
}
```

- **English is the reference.** Every key comes from `en.json`. If a language
  leaves a key out, the English text is shown instead, and the build prints
  `warning: nl.json: clock.paused isn't translated, using English`.
- **Lists must keep their length and order.** For example, a toolbox list must
  have one entry per toolbox item, in the same order as English, because each
  entry matches the code that item inserts. A list of the wrong length stops the
  build with an error that says which list.
- **`{app}`** in the `ui` texts is replaced by the app's name, and **`{n}`** in
  Redox's `cation` and `anion` by a number of electrons. Put them where your
  language needs them: `"Impossible d'ouvrir {app}"`.
- **Characters:** the calculator's font has Latin-1 (U+0020–U+00FF), so
  accents such as é, ë, ï, ç and ß work. Other characters show as `?`.
- **Space:** the screen is 320 pixels wide. After changing text, run
  `make visual-test` and look at the frames in `build/visual/language-*` and `build/visual/redox*`
  (see `AGENTS.md`).

## Adding a language

1. Copy `en.json` to `<code>.json` and translate it.
2. In `kernel/abi/src/lang.rs`, add the language at the **end** of `Lang` and
   `Lang::ALL`, and give it its name in `native_name`. The number is saved in
   the settings, so existing languages keep theirs.
3. Add `<code>` at the same position in `LANGUAGES` in `tools/i18n.rs`.

The build fails until steps 2 and 3 agree.
