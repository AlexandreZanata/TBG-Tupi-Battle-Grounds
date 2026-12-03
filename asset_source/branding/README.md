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
| `exports/icons/icon_*.png` | Field seal reference exports at 16 to 512 px |
| `../../assets/branding/icon_32.png`, `../../web/landing/` | Web client favicon, landing favicons, header wordmark and footer seal |

## Official desktop icon and Tupi Coin

The project owner supplied the two original PNGs and authorized distribution
of the icons with TBG Origins under the [project license](../../LICENSE).
The checked-in desktop master is a lossless 512 px reduction of the
application art. The coin master trims and cleans the transparent rim,
keeps the gold relief and centers it on a 256 px square with transparent
padding.

| Owner-supplied original | Original SHA-256 | Prepared master |
| --- | --- | --- |
| Gold Dinosaur Skull Medallion.png | `97ba27a6938054ab9671ba7df4e48ad7927910fd32b5c00d65c7833fcc759d6e` | [Desktop icon](desktop-icon.png) |
| Tupi Coin_ Ancient Dinosaur Skull Emblem.png | `0844fb958d5dcf57f44cbc185e5574ac5434a055340ac0d20744c90892e8ead7` | [Tupi Coin](tupi-coin.png) |

Run the desktop and currency export with Python 3 and Pillow:

```sh
python3 tools/assets/branding/export_desktop.py
```

| File | Use |
| --- | --- |
| [Windows ICO](../../packaging/windows/tbg-origins.ico) | Embedded executable icon at 16, 24, 32, 48, 64, 128 and 256 px |
| [Linux PNG](../../packaging/linux/tbg-origins.png) | 256 px icon for the installed desktop entry |
| [Tupi Coin PNG](../../assets/ui/icons/tupi_coin.png) | 128 px transparent sprite ready for future native UI integration |
