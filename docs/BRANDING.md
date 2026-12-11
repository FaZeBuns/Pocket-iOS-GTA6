# Pocket-iOS logo and launcher art

Two ways to get the art:

1. **Built in (already done):** `python tools/make_branding.py` draws the icon, the `.ico` and the animated banner from code. Change the colours at the top of that file and run it again.
2. **Your own art:** make an image in Gemini with the prompts below, then run `python tools/import_icon.py <file.png>`.

---

## Copy-paste prompts for Gemini

### Prompt A — app icon (square)

> Create a square app icon, 1024x1024, no text and no letters. A glossy black modern iPhone stands upright in the centre of a deep near-black navy background (#0a0a14). Its screen shows a synthwave Miami sunset: hot magenta (#ff2d78) to cyan (#00e5ff) gradient sky, a bright retro sun with thin horizontal scan lines, and one black palm tree silhouette in front. Thin chrome bezel, soft cyan rim light along the phone edges, a faint magenta glow halo behind the phone, a thin neon grid on the floor. Crisp, high contrast, glossy 3D render, app-store icon style, centred, the phone fills about 75 percent of the frame. No text, no letters, no numbers, no logo, no watermark, no border.

### Prompt B — animated banner (wide)

> Create a wide cinematic synthwave banner, 16:9. Miami Vice sunset over the ocean: magenta to cyan gradient sky, a large retro sun with horizontal scan lines, palm tree silhouettes on both edges, calm water with neon reflections, dark purple foreground, small dark city skyline on the horizon. On the right side, a modern black iPhone floats at a slight angle with the same sunset glowing on its screen. Keep the left 40 percent of the image dark and simple, because a white title is placed there. Soft pink and cyan neon glow, subtle vignette, crisp digital painting. No text, no letters, no logo, no watermark.

**Negative / follow-up prompt** if Gemini adds text or clutter:

> Remove all text, letters and numbers. Keep the left 40 percent dark and empty. Do not add a frame or border.

### Prompt C — banner motion (for a real video or GIF)

Gemini Video or Flow: use Prompt B as the first frame, then:

> Animate this scene. The sun slowly pulses its glow, the light reflections on the water shimmer, the palm fronds sway a little, a soft diagonal light sweep moves left to right, and the phone bobs one pixel up and down. Loop smoothly. Keep the composition and colours the same. No text.

---

## Specs to keep the launcher sharp

| Asset | Size | Notes |
|---|---|---|
| Icon | 1024x1024 PNG | Square, no transparency needed, no text at small sizes |
| Windows icon | `launcher/assets/pocket.ico` | 16, 24, 32, 48, 64, 128, 256 px in one file |
| Banner | 560x132 px, animated GIF | The window shows it at 438x104, so keep the title readable |
| README logo | 1280x320 PNG | Icon on the left, wordmark on the right |

## Install your art

```powershell
# icon from any square PNG
python tools/import_icon.py path\to\icon.png

# banner: overwrite the still and the GIF, then rebuild
copy path\to\banner.gif launcher\assets\banner.gif
cd launcher
cargo build --release
```

The launcher embeds `launcher/assets/banner.gif` in the exe, so a launcher-only download keeps the animation.

## Rules

- Bebas Neue is used for the wordmark and is licensed under the SIL Open Font License. Its licence is in `tools/fonts/OFL-BebasNeue.txt`. Do not sell the font on its own.
- Do not use Apple logos, the GTA VI logo, or any Rockstar artwork. The icon must be your own drawing.
- Keep `assets/branding/icon.png` as the source. It is the file to edit next time.
