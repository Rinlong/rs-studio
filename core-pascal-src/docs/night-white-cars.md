# White cars and glowing wet roads after dark

## Symptom

On a GTX 10 card, cars, wet roads and other shiny surfaces glow white at night, as if they still reflected the noon sky. It is strongest shortly after the clock moves from day to night and can last for minutes.

## Cause

`Run-Pascal.cmd` and the launcher set `LARP_SKIP_PIPELINES=f22a76fcb967ee59,b58eb3ca6ee46427,f607780aa8e502d0`. Those are the screen probe trace, the irradiance cache gather and the irradiance shadow trace. They were skipped since 0.9.3 to keep white grain out of interiors (#73).

They also refresh the title's bounced light. With them skipped, the light stored during the day is not replaced after dark, and the night exposure raises it to white. The gloss and miss-program settings in `ambient-live.txt` can dim the result but do not remove its source.

## Fix

Neither launcher sets `LARP_SKIP_PIPELINES` any more. The launcher still clears a value left in its own environment.

To skip the programs again, add this line to `ambient-live.txt` (it is read while the game runs):

```
skip=f22a76fcb967ee59,b58eb3ca6ee46427,f607780aa8e502d0
```

## Grey fill off

Both shipped lighting profiles now set `neutral=0` instead of `neutral=2`. That setting replaces the diffuse bounced light with a flat grey. It was made to work in 0.9.12 to hide coloured grain at night (#120), while the three programs above were being skipped.

With the programs running, the fill does harm in daylight. In a motel walkway at noon it gave near-black walls, chalky skin, a white puddle and white blobs on a fire extinguisher and a chair. `neutral=0` cleared all of them in three launches on two maintainer builds, switched back and forth while the game ran, and also with `raymiss=1` as shipped. In the car park outside, the white trim, window edge and wheels on a black car and the white edges on wet ground went away the same way. Of the other settings tried alone, only `ambient=0` lit the scene, and it kept the white puddle and blobs.

Turn off the skip and the fill together. `neutral=0` was not tested with the programs skipped, where the night grain from #120 may come back.

## Measurements

GTX 1080 Ti, a maintainer build of 0.9.16, not this exact tree. Six benchmark routes per run, each flown at 12:00 and then 22:00, frame recorder off, no refused pipelines. `LARP_AMBIENT_DIAG=1` logs the mean bounced light every 5 s.

| Run | Skipped programs | Night bounced light, median | Highest | Average fps |
|---|---|---|---|---|
| 1 | off (as before) | 0.473 | 10.541 | 34.0 |
| 2 | off (as before) | 1.694 | 13.641 | 34.2 |
| 1 | on (this fix) | 0.010 | 0.430 (one sample) | 34.2 |
| 2 | on (this fix) | 0.010 | 0.023 | 34.4 |

The same test on a second maintainer build with `raymiss=0` and `gloss=1.5` in `ambient-live.txt`, one run per setting: median 0.659, highest 8.031 with the programs off; median 0.010, highest 0.023 with them on; 35.2 fps both ways.

In the frames compared from each run, the white cars, shorelines and wet edges are there with the programs off and gone with them on. The fps differences are too small to mean anything.

With `neutral=0` and the programs on, one run on a maintainer build with `raymiss=0` and `gloss=1.5`: night bounced light median 0.026, highest 1.072 (one sample, while the scene was still darkening), 35.5 fps against 34.4 with `neutral=2`. No coloured grain or white cars in the night frames checked, including lamps, palms and foliage.

## Not tested

- The Chapter 3 house from #73. Watch for blue-white specks in dark hallways there.
- Cards other than the GTX 1080 Ti.
- (Since tested) The phone screen in daylight, which #68 reported washing out with these programs on: it did, because of the mod's own daylight boost, now removed (`docs/phone-daylight-regression.md`).
