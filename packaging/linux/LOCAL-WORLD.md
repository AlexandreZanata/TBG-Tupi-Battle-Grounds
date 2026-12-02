# Local World

Open **TBG Origins — Local World** (Portuguese **Mundo local**) from the Linux application menu. Docker with the Compose plugin must already be available to your user through a local Unix socket. The first launch downloads the pinned PostgreSQL 19 image if necessary. The server, database and account portal listen on loopback.

1. Choose **Account** in the launcher. Select the key method, create your account and save the displayed key privately.
2. Select a character, then download the game session from the account portal. Drop the downloaded session file on the local launcher and choose **Enter world** to enter this world.
3. Closing the game stops the server and PostgreSQL container. Reopen **Local World** to continue the same character. A game session lasts eight hours. After it expires, use the saved key to sign in and download another session.

This local launcher leaves mail delivery disabled. **Local Hunt** runs a separate temporary world. The public beta uses its own server and credential profile.

The local world directory is `$XDG_DATA_HOME/tbg-origins-local-world`, or `~/.local/share/tbg-origins-local-world` by default. It holds the private database configuration, the local player's launcher profile, the selected loopback ports, the latest service log and the catalogs needed for upgrades. The PostgreSQL data is in the named Docker volume belonging to the project recorded in `postgres.env`. Keep both the private directory and the volume when backing up or moving the world. Avoid printing or sharing the environment file. Only one launcher owns each world at a time.

The launch script applies additive schema migrations and rebinds changed catalogs through the server's normal validation. If saved positions or content references are incompatible, startup stops and preserves the database. Inspect `service.log` for server startup and use `play-world.sh` from a terminal to see migration or Docker messages.

The main TBG Origins menu entry and the unqualified `tbg-origins` command open the online launcher. Use the separate Local World entry to play with your private save. Set `TBG_ORIGINS_SERVER` to launch a compatible custom endpoint.
