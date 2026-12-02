"""Paint shell freckles, bone pores and axial twig fibres into a compact PBR atlas."""

import numpy as np


def paint(seed, kind, size=512):
    nest = kind == "roost_nest"
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / size
    noise = rng.normal(0, 0.026, x.shape)
    phase = 5 * np.sin(y * 16 + 0.8 * np.sin(x * 19))
    fibre = (0.5 + 0.5 * np.sin(x * 750 + phase + 1.4 * np.cos(x * 87)))**4
    clouds = np.sin(x * 65 + np.sin(y * 54)) * np.sin(y * 83 + np.cos(x * 20))
    pores = np.maximum(0, clouds - 0.58) * 1.8
    shell = y < 0.5
    wood = np.where((x < 0.5)[..., None], [0.40, 0.27, 0.16], [0.61, 0.48, 0.29])
    grain = np.clip(0.85 + 0.23 * fibre + noise, 0.55, 1.18)
    ivory = np.array([0.76, 0.77, 0.61] if nest else [0.79, 0.70, 0.52])
    color = np.where(shell[..., None],
                     ivory * (0.97 + 0.05 * clouds - pores * (0.61 if nest else 0.26) + noise)[..., None],
                     wood * grain[..., None])
    if kind in ("tree_fern", "cecropia", "parana_pine"):
        rib = np.exp(-np.abs(np.sin(x * np.pi * 6)) * 24)
        veins = np.maximum(0, np.sin(y * 135 + np.abs(np.sin(x * 18)) * 12))**5
        leaf = [0.22, 0.41, 0.18] if kind == "tree_fern" else (
            [0.37, 0.52, 0.24] if kind == "cecropia" else [0.20, 0.37, 0.26])
        lamina = np.array(leaf) * (0.77 + 0.28 * clouds + 0.27 * veins + noise)[..., None]
        color = np.where(shell[..., None], lamina + rib[..., None] * [0.09, 0.13, 0.035], color)
    if kind in ("roost_track", "camp_hearth"):
        from . import traces
        color = traces.paint(kind, x, y, clouds, grain, noise)
    if kind == "strata":
        # Natural weathered South American gray-ochre sandstone & ironstone strata (NO bright orange!).
        fold = np.sin(x * 36 + y * 9) * 1.4 + np.cos(x * 18 - y * 5) * 2.1
        grain = np.sin(y * 520 + fold) * 0.14 + np.sin(y * 92 + fold) * 0.16 + 0.98
        crack = np.exp(-np.abs(np.sin(x * 26 + y * 14 + fold * 0.6)) * 22.0)
        color = np.array([0.46, 0.41, 0.35]) * (grain + 0.10 * clouds + noise)[..., None]
        # Warm ironstone strata bands + dark weathered shale ledges + muted crevice moss!
        band = 0.5 + 0.5 * np.sin(y * 58 + fold * 0.65)
        color = color * (0.78 + 0.34 * band[..., None]) + (band ** 3)[..., None] * np.array([0.07, 0.035, 0.01])
        color *= 1.0 - crack[..., None] * 0.58
        moss = np.clip((clouds - 0.32) * 2.2, 0.0, 1.0) * np.clip((y - 0.55) * 2.4, 0.0, 1.0) * 0.48
        color = color * (1.0 - moss[..., None]) + np.array([0.16, 0.25, 0.10])[None, None, :] * moss[..., None]
    height = np.where(shell, -pores * 0.22 + noise * 0.65, fibre * 0.48 + noise)
    if kind == "strata":
        seam = np.exp(-np.abs(np.sin(y * 43 + fold * 0.42)) * 14.0)
        ledge = 0.5 + 0.5 * np.sin(y * 89 + fold)
        height = 0.34 * ledge + 0.22 * seam + 0.28 * grain - 0.45 * crack + noise
    elif kind == "tree_fern":
        height = np.where(shell, 0.26 * veins + 0.50 * rib + noise * 0.30, height)
        lamina = np.clip(0.54 + 0.19 * np.sin(y * 16 + 2 * np.cos(x * 14)) + 0.23 * clouds, 0, 1)
        color += (shell * lamina)[..., None] * np.array([0.040, 0.056, 0.012])
    dy, dx = np.gradient(height)
    normal = np.stack((-2.2 * dx, -2.2 * dy, np.ones_like(dx)), axis=-1)
    normal = normal / np.linalg.norm(normal, axis=-1, keepdims=True) * 0.5 + 0.5
    orm = np.stack((0.93 - 0.12 * pores, np.where(shell, 0.63 + 0.11 * pores, 0.89 - 0.07 * fibre),
                    np.zeros_like(x)), axis=-1)
    if kind == "strata":
        orm[..., 0] = 0.73 + 0.24 * ledge
        orm[..., 1] = np.clip(0.86 + 0.055 * ledge - 0.17 * seam, 0.62, 0.97)
    elif kind == "tree_fern":
        orm[..., 1] = np.where(shell, 0.61 + 0.18 * veins - 0.09 * rib, orm[..., 1])
    return {name: np.dstack((np.clip(array, 0, 1), np.ones(x.shape)))
            for name, array in (("color", color), ("normal", normal), ("orm", orm))}
