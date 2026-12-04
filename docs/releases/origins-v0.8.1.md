# TBG Origins 0.8.1 — Living Prehistory

The Windows client now starts on a fresh Windows 10 or 11 installation. The 0.8.0 client asked for the Visual C++ runtime (`VCRUNTIME140.dll`), which many computers do not have. The runtime is now part of the executable, and the release build refuses any Windows executable that would need it.

Everything else matches [0.8.0](origins-v0.8.0.md): world protocol 1.19, catalog revision 16 and database schema 10, with backend migrations up to 1012. The Linux client is unchanged and remains the visual reference.
