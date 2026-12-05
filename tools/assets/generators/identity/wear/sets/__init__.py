"""Every wear design by item id: the seven sets and the accessories (ADR-0048). A design builds one LOD of
its piece into a `WearMesh` from the canonical `Body`; the item's catalog entry is passed for its slot,
hidden regions and dye flag."""

from . import explorer, herbalist, hunter

DESIGNS = {**explorer.DESIGNS, **hunter.DESIGNS, **herbalist.DESIGNS}
