# Illustrated desktop login

The native launcher uses the approved 1920 × 1080 cover when the artwork
is present in its asset directory. The cover fills the window with a centered
crop. The home and sign-in panels are centered, and the cover occupies the
background without the old logo or a second character model. Registration
by email or explorer key adds a 60% neutral gray overlay over the cover,
behind the live selected character and the form. Later onboarding uses
the existing scenery. Asset packages without the new cover keep the previous
layout and artwork.

The cover was generated with ImageGen for TBG Origins using the game's
explorer and musket models, Tyrannosaurus model, and Outer Forest colors as
references. The checked-in PNG is the approved Full HD export, with SHA-256
7a5c1c4d2957b693c7532e74e21afda998f3a35d9cf600062e26b0002df90926.
Both native package scripts copy the full asset tree.

[Home at 1920 × 1080](media/illustrated-login/menu-1080.jpg) ·
[Sign-in at 1920 × 1080](media/illustrated-login/login-1080.jpg) ·
[Registration at 1920 × 1080](media/illustrated-login/register-1080.jpg)

## Linux validation

- The scoped native build completed under the shared validation lock with
  two jobs using the existing Forge dev cache.
- The client located its adjacent assets and opened the illustrated home
  screen through its normal launcher entry. The panel centers in the
  1280 × 720 and 1920 × 1080 home captures and the Full HD sign-in capture
  were within 0.5 pixels per axis of the viewport center.
- On a private Xvfb display with Vulkan, opening **Conta do explorador**
  showed the sign-in form using a local endpoint. The registration capture
  is the approved Linux preview with the 60% overlay. It shows the original
  cover beneath the live character and form.
- The same client opened the home and sign-in flows with an older asset
  directory that lacked the approved cover.

Native Windows rendering and authenticated account submission remain
unverified.
