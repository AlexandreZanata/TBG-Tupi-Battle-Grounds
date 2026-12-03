# Frontier valley plate

The original landscape in `assets/ui/main_menu/frontier.png` was generated for TBG Origins with OpenAI ImageGen on 2026-12-03. The scene was art-directed from the supplied written brief. No stock photography, third-party game imagery or lettering was used.

The native master is 1672 × 941. A shaded outpost frames the explorer on the left, a sauropod crosses the river below the falls, and a timber watchtower catches the sun on the right. The 3D explorer, interface and brand are rendered separately. The desktop renderer crops centrally to cover the window and selects the smaller PNG for windows up to 1280 physical pixels wide.

To rebuild the small texture with Pillow, run this from the repository root.

```python
from PIL import Image, ImageOps
source = Image.open("assets/ui/main_menu/frontier.png")
small = ImageOps.fit(source, (1280, 720), method=Image.Resampling.LANCZOS)
small.save("assets/ui/main_menu/frontier_1280.png", optimize=True)
```
