# Some starts have no sun

## What it looks like

Daylight is flat and dark for the whole session, with no sun shadows. Restarting the game usually brings the sun back. It is decided while the world loads: a session either has the sun or it does not.

In the log, a start with the sun has a line saying that a program "runs with its walks" for `a1b20bc47e3c9597` (`RTDistantShadowTrace32_Tiled`). A start without the sun never has it: the title does not dispatch the sun shadow pass at all.

## Cause

The lighting split in `apps/larp/src/subrender.rs`. It records the light pass in up to four parts on several threads. Turning it off makes the fault go away; which step goes wrong is not known. One lead: with `LARP_LIGHTING_3WAY_SYNC` at its default (`none`), parts B and C do not wait for part A. `past46`, `past47` and `full` have not been tested against this fault.

## Measurements

GTX 1080 Ti, 16-core processor, driver 582.66, Series S preset at 1920x1080. Same save, weather and time of day in every start. Starts that reached the world:

| Test | Split on: no sun | Split off: no sun |
|---|---|---|
| Extra recording threads on / all off | 10 of 30 | 0 of 29 |
| Parts of the thread feature, one at a time | 11 of 24 | 0 of 24 |
| Lighting split alone / phase 11 split alone | 5 of 14 | 0 of 13 |
| Lighting split off, everything else at its default | 8 of 19 | 0 of 20 |
| **Total** | **34 of 87** | **0 of 86** |

In the first two rows "off" also turns off other parts of the thread feature. The last two rows change the lighting split by itself.

Frame time in the last test, starts with the sun only: 28.47 ms with the split on (11 starts), 28.49 ms with it off (20 starts). Other processors and cards have not been measured.

A separate fault, a stop about five seconds into the start with exception `0x80000003`, happened with the split on and off. This change does not address it.

## Change

`Run-Pascal.cmd` and the launcher set `LARP_LIGHTING_SPLIT=0`. The extra recording threads, the scheduling change and the phase 11 split stay on.

To turn the split back on, set `LARP_LIGHTING_SPLIT=1` before starting `Run-Pascal.cmd`.
