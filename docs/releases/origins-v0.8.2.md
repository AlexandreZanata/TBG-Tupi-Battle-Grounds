# TBG Origins 0.8.2 — Living Prehistory

Computers with four or five processor threads can now enter the world. Bevy's model loader nested every queued model on the single asset thread these machines get, and the client stopped with a stack overflow while the world loaded, on Windows and Linux alike. The asset threads now have room for the whole world.

Everything else matches [0.8.1](origins-v0.8.1.md): world protocol 1.19, catalog revision 16 and database schema 10, with backend migrations up to 1012.
