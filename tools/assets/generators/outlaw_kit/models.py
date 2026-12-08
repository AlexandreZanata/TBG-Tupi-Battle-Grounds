"""Design key -> model callable(lod) -> OutlawMason, for every outlaw kit piece."""

from . import buildings, camp, fort

MODELS = {
    "wall": fort.wall,
    "wall_corner": fort.wall_corner,
    "wall_stone": fort.wall_stone,
    "watchtower": fort.watchtower,
    "gate": fort.gate(False),
    "gate_m": fort.gate(True),
    "barricade_ashclaw": camp.barricade_ashclaw,
    "barricade_ironfang": camp.barricade_ironfang,
    "barricade_frostcrown": camp.barricade_frostcrown,
    "shelter": camp.shelter,
    "tent_ashclaw": camp.tent_ashclaw,
    "tent_ironfang": camp.tent_ironfang,
    "tent_frostcrown": camp.tent_frostcrown,
    "depot": buildings.depot,
    "stable": buildings.stable,
    "ruined_house": buildings.ruined_house,
    "ruins": buildings.ruins,
    "cart": buildings.cart,
    "banner_ashclaw": camp.banner("ashclaw"),
    "banner_ironfang": camp.banner("ironfang"),
    "banner_frostcrown": camp.banner("frostcrown"),
    "hearth": camp.hearth,
    "forge": camp.forge,
}
