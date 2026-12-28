# Changing settings while the game runs, from a file

Set `LARP_SETTINGS_LIVE=<file>` before the start. The file holds `key = value` lines with the keys and values of
`settings.ini`:

```ini
draw_scale = 70%
global_illumination_quality = low
```

- It is checked every quarter second and applied like a change in the `F10` menu.
- Nothing is saved to `settings.ini`. A line taken out of the file goes back to what the run had before.
- A setting in the file wins over its environment variable.
- A setting that only takes effect at the next start (such as `resolution`) is refused, and the log says why
  (`settings live: ...`).
- The file is first read once the game is in play, not on the loading screen. A render scale (`upscaler_mode`) given
  earlier closed the game with `0xC0000005` at title+0xBFB84C or title+0x577D579.

`<file>.frames.csv` gets the number of frames begun so far every quarter second (`unix_ms,frames`). The frame time of any
stretch of the run is the time between two of its lines divided by the frames between them.

This is made for comparing settings in one run: the same place, light and traffic, with no restart in between. Give the
picture a few seconds to settle after a change before measuring.
