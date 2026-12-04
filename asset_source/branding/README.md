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
| `../../assets/branding/icon_32.png` | Field seal favicon for the browser game |

## Official desktop icon and Tupi Coin

The project owner selected the ImageGen fossil relief as the official
application icon. The art direction uses a gold theropod skull with four
bold teeth, two recessed cavities and a chamfered frame on deep green.
The 512 px master retains the transparent perimeter. The owner-supplied
coin master uses a transparent, padded 256 px canvas. The published art
uses the [project license](../../LICENSE).

| Approved artwork | Original SHA-256 | Prepared master |
| --- | --- | --- |
| Minted Fossil | `aa4785c50048c519aba690b907df77d767c9a0644b1fdb92646d1277db7b0edc` | [Desktop icon](desktop-icon.png) |
| Tupi Coin_ Ancient Dinosaur Skull Emblem.png | `0844fb958d5dcf57f44cbc185e5574ac5434a055340ac0d20744c90892e8ead7` | [Tupi Coin](tupi-coin.png) |

Run the desktop and currency export with Python 3 and Pillow:

```sh
python3 tools/assets/branding/export_desktop.py
```

| File | Use |
| --- | --- |
| [Windows ICO](../../packaging/windows/tbg-origins.ico) | Embedded executable icon at 16, 24, 32, 48, 64, 128 and 256 px |
| [Linux PNG](../../packaging/linux/tbg-origins.png) | 256 px icon for the installed desktop entry |
| [Tupi Coin PNG](../../assets/ui/icons/tupi_coin.png) | 128 px transparent sprite used by the HUD purse, market and workshop |

## Landing page identity

The project owner supplied the [square reference](landing-logo.webp).
Its original PNG has SHA-256
`dcffae7796b66a9dda334a174a6f3a3800add0e20bcc6d6833b04716071ada38`.
The promotional site uses the [horizontal ImageGen adaptation](landing-logo-wide.webp).
Its last design instruction was to place T first, B in the center and G
at the right, with ORIGINS below, while preserving the dinosaur skull,
gold frame, emerald stone and transparent exterior of the 3:1 plaque.
The generated PNG has SHA-256
`66f6ab731e9593a7a7f6012f189687bf2db4f481ed9346c6731aa29ddee5b264`.
The site uses the official Minted Fossil as its browser icon.

Regenerate the promotional logo and browser icons with Python 3 and Pillow.

```sh
python3 tools/assets/branding/export_landing.py
```

| File | Use |
| --- | --- |
| [192 px WebP](../../web/landing/media/origins-logo-192.webp) | Logo for the header, footer and supporting pages |
| [384 px WebP](../../web/landing/media/origins-logo-384.webp) | Hero logo for standard-density displays |
| [768 px WebP](../../web/landing/media/origins-logo-768.webp) | Hero logo for high-density displays |
| [32 px PNG](../../web/landing/media/icon-32.png) and [ICO](../../web/landing/favicon.ico) | Browser tab icons at 16, 32 and 48 px |
| [180 px PNG](../../web/landing/apple-touch-icon.png) | Touch bookmark icon |
