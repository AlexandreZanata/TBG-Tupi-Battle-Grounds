# ADR-0027 evidence — riding, dismounting and mounting

Branch `phase/origins-beta`, 2026-12-01. Validation level: work front.
The affected tests ran once, and the release server and client were
exercised locally.

![Riding, dismounting, on foot and mounting in the game](media/adr0027-riding.jpg)

Release server (`serve --dev`) and the release client with `--ride-demo`
(dismount, walk 4 m, walk back, mount, in a loop) under Xvfb at 1600×900.
The views are cropped and enlarged 2× around the character. In 60 s the
loop completed five dismount–walk–mount cycles with no errors. Riders land
and climb on the mount's left (asset +X, ART-007). Assets: `human_base`,
`raptor_saddle` and `raptor_forest` with sockets, registry revision 128
(AF06/AF07 evidence).

## Tests

| Command | Result |
|---|---|
| `cargo test -p tbg-world-core` | All passed, including `adr0027_riding_contract` (6: dismount parks the mount and lands the rider on its left; the rider moves with its own step; mounting needs reach and restores the form where the mount stood; requests out of turn are refused; on foot no strike and no passage; a leaving rider takes its mount) and `p06_content_contract` (revision 4, ninth ordinal `rider`) |
| `cargo test -p tbg-world-protocol` | All passed, including `adr0027_wire_contract` and the v1.5 fixtures |
| `cargo test -p tbg-world-server --lib` | 18 passed |
| `p07`, `p08_multiplayer`, `p08_predecessor`, `p09`, `p10` server contracts and `p12_load_contract`, each on its own throwaway PostgreSQL 19 | 4, 1, 1, 2, 3 and 3 passed |
| `cargo test -p tbg-world-client --lib` | 29 passed, including the on-foot movement context and ride intents in sequence |

Two client faults were found and fixed on the way: the local snapshot
accepted only a mount as the character's own row (a dismounted client
would have stopped applying views), and the next profile was taken from
the previous row.

## Pending

- The owner's play check on the desktop and visual review of the human.
- The VPS runs wire 1.4: the 1.5 client joins it only after the server
  update (catalog rebind to revision 4).
- On larger Evolution forms the saddle grows with the mount while the rider
  keeps its size, so the stirrups sit lower than the feet.
- Windows and desktop web parity.
