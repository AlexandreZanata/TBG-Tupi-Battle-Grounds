# TBG Origins identity

The field seal depicts an articulated theropod skull set into an octagonal
survey instrument. The menu lockup pairs bronze relief lettering with a
smaller, widely spaced inscription. Both alphabets and the fossil contour
are original editable paths. The art uses the project license and includes
no font files, reference tracings, stock images or third-party inputs.

Edit the letterforms, skull, dial, finishes and arrangement in
[frontier-seal.svg](frontier-seal.svg). Each component has a stable SVG ID.
Build exports from the repository root with Python 3, Pillow and Inkscape:

```sh
python3 tools/assets/branding/export.py
```

The original production run used Inkscape 1.2.2 and Pillow 12.2.0. The
[provenance record](../../assets/branding/provenance.json) identifies the source
and exporter by SHA-256. Generated paths follow their packaging role.

| File | Use |
| --- | --- |
| `exports/logo_main.png` | 2880 px transparent cinematic master |
| `../../assets/branding/logo_menu.png` | 896 px launcher wordmark |
| `exports/logo_horizontal.png` | Wide header and partner placement |
| `exports/logo_simplified.png`, `exports/logo_monochrome.png` | Small placement and single-ink reproduction |
| `exports/logo_dark_surface.png`, `exports/logo_light_surface.png` | Wordmarks tuned for the named background |
| `exports/logo_symbol.svg`, `exports/logo_symbol.png` | Independent field seal |
| `exports/icons/icon_*.png` | App icons at 16, 24, 32, 48, 64, 128, 180, 256 and 512 px |
| `../../packaging/windows/tbg-origins.ico` | Seven embedded Windows icon resolutions |
| `../../packaging/linux/tbg-origins.png` | Desktop entry's installed 256 px icon |
| `../../assets/branding/icon_32.png`, `../../web/landing/` | Web client favicon, landing favicons, header wordmark and footer seal |
