# App icon source

The app icon is a grinning cassette in crayon: scribbled reds and oranges on white paper, the reels
as two staring eyes, a jagged grin underneath. Its look follows the sleeve of Laurent Garnier's
*Unreasonable Behaviour* (2000, illustrated by Seb Jarnot). It's an original drawing and doesn't
copy the sleeve.

`icon.html` draws it with code. The crayon strokes are random but come from a fixed seed, so the
same options always give the same icon, pixel for pixel. Open the file in a browser to see it.

## Changing it

Edit `icon.html`, then run:

```sh
./render.sh          # the chosen sleeve crayons
./render.sh ember    # or another set: crayon, ember, cold, app
```

That redraws `../app-icon.png` (1024 px) and regenerates the sizes the app uses: `icon.png`, which
is the window icon on Linux, `icon.ico` for the Windows installer, and the 32, 64, 128 and 256 px
PNGs. It needs Google Chrome (or another Chromium-based browser in `CHROME`) and the Tauri CLI.

The drawing is on a 100 × 100 grid inside a rounded tile. `scribble` fills a shape with crayon
strokes, `voidShape` leaves a white hole with a blue pencil edge, `eye` and `grin` draw the face.
At full size the strokes are made finer and more numerous than in the small sketches, so they read
as crayon rather than marker.

It was chosen as study 34 of a sheet of icon sketches, which is why its seed is 33.
