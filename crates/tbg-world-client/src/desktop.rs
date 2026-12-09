//! Native entry points for the game, Asset Lab and offline practice.

use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::ExitCode,
};

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use tbg_world_client::asset_lab::{AssetLabPlugin, INTERACTIVE_CEILING, LabOptions, SCENARIOS};
use tbg_world_client::assets::{AssetId, AssetRegistryPlugin, REGISTRY_PATH};
use tbg_world_client::{game, launcher, prototype};

const USAGE: &str = "\
usage: tbg-world-client --asset-lab [options]

  --asset-root DIR         directory holding registry.json (default: ./assets)
  --asset ID               asset selected at start
  --creature-lab           Creature Lab: experimental species from creature_lab/registry.json
  --animation STATE        animation state selected at start
  --instances N            1, 10, 25, 50, 100, 200, 300 or 500
  --profile-grip           measure the gameplay solver on each attached weapon
  --allow-large-scenario   permit more than 50 instances (a capacity run)
  --skeleton --sockets     start with the overlays visible
  --wireframe              show the first static subject's wireframe
  --position-cm X,Z        simulated position on the authoritative plane
  --facing 0..7            simulated C007 facing index
  --attach SOCKET=ID       attach an asset to a socket of the subject
  --capture FILE.png       save one frame and exit
  --report FILE.json       save the observation report and exit
  --capture-after SECONDS  settle time before capturing (default 1.5)
  --no-panel               hide the text panel
  --camera-distance M      orbit distance in meters (default 5.5)
  --camera-target X,Y,Z    Pose Lab: orbit this point in meters instead of the chest
  --camera-yaw R           Pose Lab: orbit yaw in radians (default 0.6)
  --camera-pitch R         Pose Lab: orbit pitch in radians (default 0.35)
  --stroke S               Pose Lab with --profile-grip: aim:SECONDS, release:T or reload:T
  --hand-pose NAME         Pose Lab: hold both hands in a named hands.json pose
  --aim-pitch R            Pose Lab with --stroke: aim this far above the horizon (radians)
  --mount ID               Pose Lab: seat the subject on this mount with its fitted saddle; the
                           support hand rests on the saddle horn unless a --stroke runs
  --offhand play|none      Pose Lab seated: the support hand as in play, or off the horn (clip only)
  --volumes                Pose Lab: draw the clearance capsules, saddle horn and support goal
  --rest-after SECONDS     Pose Lab: let go of the --stroke after SECONDS, fading to rest
  --play                   Pose Lab standing: arms and weapon as play drives them on foot (rest
                           carry, support hand; walk or run from --animation)
  --trace-frames           Pose Lab: record one pose sample per frame in the report (motion.trace)
  --timeline SCRIPT        Pose Lab: TIME:ACTION list (clip=NAME, gait=idle|walk|run, aim:S,
                           release:A..B, reload:A..B, rest), e.g. 0:clip=idle,1:aim:2,1.6:rest
  --spacing M              meters between instances, 0.8 to 20 (default 2.5)
  --look L                 ADR-0047 identity_human instances wear a recipe: 96 hex digits,
                           preset:N, or varied:SEED for a distinct look per instance
  --wear W                 ADR-0056 pieces over the look: set:NAME[@DYE], items:A,B[@DYE],
                           or varied:SEED for a different set and dye per instance
  --detail D               graphics profile: low, medium, high or ultra (texture filtering)
";

struct Launch {
    asset_lab: bool,
    asset_root: Option<PathBuf>,
    allow_large: bool,
    options: LabOptions,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Launch, String> {
    let mut launch = Launch {
        asset_lab: false,
        asset_root: None,
        allow_large: false,
        options: LabOptions::default(),
    };
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        let options = &mut launch.options;
        match flag.as_str() {
            "--asset-lab" => launch.asset_lab = true,
            "--allow-large-scenario" => launch.allow_large = true,
            "--profile-grip" => options.profile_grip = true,
            "--skeleton" => options.show_skeleton = true,
            "--sockets" => options.show_sockets = true,
            "--wireframe" => options.show_wireframe = true,
            "--no-panel" => options.hide_panel = true,
            "--creature-lab" => options.creature_lab = true,
            "--spacing" => options.spacing_m = number(&value()?, "--spacing")?,
            "--camera-distance" => {
                options.camera_distance = number(&value()?, "--camera-distance")?
            }
            "--camera-yaw" => options.camera_yaw = number(&value()?, "--camera-yaw")?,
            "--camera-pitch" => options.camera_pitch = number(&value()?, "--camera-pitch")?,
            "--camera-target" => {
                let text = value()?;
                let parts: Vec<&str> = text.split(',').collect();
                let [x, y, z] = parts[..] else {
                    return Err("--camera-target expects X,Y,Z".to_owned());
                };
                options.camera_target = Some(Vec3::new(
                    number(x, "--camera-target")?,
                    number(y, "--camera-target")?,
                    number(z, "--camera-target")?,
                ));
            }
            "--stroke" => options.stroke = Some(value()?),
            "--hand-pose" => options.hand_pose = Some(value()?),
            "--aim-pitch" => options.aim_pitch = number(&value()?, "--aim-pitch")?,
            "--mount" => options.mount = Some(asset_id(&value()?)?),
            "--offhand" => {
                options.bare_offhand = match value()?.as_str() {
                    "play" => false,
                    "none" => true,
                    _ => return Err("--offhand expects play or none".to_owned()),
                }
            }
            "--volumes" => options.show_volumes = true,
            "--play" => options.play = true,
            "--trace-frames" => options.trace_frames = true,
            "--timeline" => options.timeline = Some(value()?),
            "--look" => {
                options.look = Some(tbg_world_client::asset_lab::look::LabLook::parse(&value()?)?);
            }
            "--wear" => {
                options.wear = Some(tbg_world_client::asset_lab::wear::LabWear::parse(&value()?)?);
            }
            "--detail" => options.set_detail(&value()?)?,
            "--rest-after" => options.rest_after = Some(number(&value()?, "--rest-after")?),
            "--asset-root" => launch.asset_root = Some(PathBuf::from(value()?)),
            "--asset" => options.asset = Some(asset_id(&value()?)?),
            "--animation" => options.animation = Some(value()?),
            "--capture" => options.capture = Some(PathBuf::from(value()?)),
            "--report" => options.report = Some(PathBuf::from(value()?)),
            "--instances" => options.instances = number(&value()?, "--instances")?,
            "--facing" => options.facing = number(&value()?, "--facing")?,
            "--capture-after" => {
                options.capture_after_seconds = number(&value()?, "--capture-after")?
            }
            "--position-cm" => {
                let text = value()?;
                let (x, z) = text.split_once(',').ok_or("--position-cm expects X,Z")?;
                options.position_cm = (number(x, "--position-cm")?, number(z, "--position-cm")?);
            }
            "--attach" => {
                let text = value()?;
                let (socket, id) = text.split_once('=').ok_or("--attach expects SOCKET=ID")?;
                options.attach = Some((socket.to_owned(), asset_id(id)?));
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let options = &launch.options;
    if options.profile_grip && options.attach.is_none() {
        return Err("--profile-grip requires --attach SOCKET=WEAPON".to_owned());
    }
    if !SCENARIOS.contains(&options.instances) || options.facing > 7 {
        return Err("--instances must be a listed scenario and --facing 0..7".to_owned());
    }
    if !(0.8..=20.0).contains(&options.spacing_m) {
        return Err("--spacing must be between 0.8 and 20 meters".to_owned());
    }
    if options.instances > INTERACTIVE_CEILING && !launch.allow_large {
        return Err(format!(
            "{} instances is a capacity run; pass --allow-large-scenario after authorization",
            options.instances
        ));
    }
    Ok(launch)
}

fn asset_id(value: &str) -> Result<AssetId, String> {
    AssetId::parse(value).ok_or_else(|| format!("{value:?} is not a valid asset ID"))
}

fn number<T: std::str::FromStr>(value: &str, flag: &str) -> Result<T, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{flag} has an invalid number {value:?}"))
}

/// The explicit option, then `TBG_ASSET_ROOT`, exe-adjacent `assets`, `./assets`, then repo copy.
fn asset_root(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    let exe_assets = std::env::current_exe().ok().and_then(|exe| {
        let dir = exe.parent()?;
        let direct = dir.join("assets");
        if direct.join(REGISTRY_PATH).is_file() {
            Some(direct)
        } else {
            dir.parent().map(|parent| parent.join("assets"))
        }
    });
    let candidates = [
        explicit,
        std::env::var_os("TBG_ASSET_ROOT").map(PathBuf::from),
        exe_assets,
        Some(PathBuf::from("assets")),
        Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets"
        ))),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|path| path.join(REGISTRY_PATH).is_file())
        .and_then(|path| path.canonicalize().ok())
        .ok_or_else(|| format!("no asset root with {REGISTRY_PATH} was found; pass --asset-root"))
}

fn run_asset_lab(args: impl Iterator<Item = String>) -> ExitCode {
    let launch = match parse(args) {
        Ok(launch) if launch.asset_lab => launch,
        Ok(_) => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let root = match asset_root(launch.asset_root) {
        Ok(root) => root,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(3);
        }
    };
    // Creature Lab: the same Asset Lab over the isolated experimental root,
    // whose registry mirrors the production schema but lists only lab species.
    let root = if launch.options.creature_lab {
        let lab_root = root.join("creature_lab");
        if !lab_root.join(REGISTRY_PATH).is_file() {
            eprintln!("no Creature Lab registry at {}", lab_root.display());
            return ExitCode::from(3);
        }
        lab_root
    } else {
        root
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: root.to_string_lossy().into_owned(),
                    // Assets ship without .meta files; never probe for them.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "TBG Origins Asset Lab".to_owned(),
                        resolution: (1280, 720).into(),
                        present_mode: if launch.options.profile_grip {
                            bevy::window::PresentMode::AutoNoVsync
                        } else {
                            default()
                        },
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((
            AssetRegistryPlugin,
            AssetLabPlugin {
                options: launch.options,
            },
        ))
        .run();
    ExitCode::SUCCESS
}

const GAME_USAGE: &str = "usage: tbg-world-client --token-file FILE [--connect URL] [--asset-root DIR] [--fullscreen] [--farm] [--ride-demo] [--diagnostics] [--terrain A|B|C] [--outpost-tour DIR] [--profile SECONDS --profile-report FILE [--profile-walk] [--profile-still PNG]]";

const PROTOTYPE_USAGE: &str = "usage: tbg-world-client --raptor-prototype [--asset-root DIR] [--window WxH] [--fullscreen] [--profile SECONDS --profile-report FILE [--profile-orbit]]";

pub(crate) fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match tbg_origins_updater::handoff(&args) {
        Ok(true) => return ExitCode::SUCCESS,
        Err(_) => eprintln!("The activated client could not start; opening the original package."),
        Ok(false) => {}
    }
    tbg_world_client::io_pool::install();
    if args.is_empty() || args.as_slice() == ["--launcher"] {
        return match asset_root(None) {
            Ok(root) => match launcher::run(launcher::LauncherOptions::from_environment(root)) {
                AppExit::Success => ExitCode::SUCCESS,
                AppExit::Error(_) => ExitCode::FAILURE,
            },
            Err(message) => {
                eprintln!("{message}");
                ExitCode::from(3)
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "--raptor-prototype") {
        return match run_prototype(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}\n{PROTOTYPE_USAGE}");
                ExitCode::from(2)
            }
        };
    }
    if args.iter().any(|arg| arg == "--asset-lab") {
        return run_asset_lab(args.into_iter());
    }
    if args.as_slice() == ["--help"] {
        println!("{GAME_USAGE}\n{PROTOTYPE_USAGE}\n{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run_game(args.into_iter()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}\n{GAME_USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run_prototype(args: &[String]) -> Result<(), String> {
    let mut root = None;
    let mut seconds = None;
    let mut report = None;
    let mut orbit = false;
    let mut resolution = (1280, 720);
    let mut fullscreen = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--profile-orbit" => orbit = true,
            "--fullscreen" => fullscreen = true,
            "--asset-root" | "--profile" | "--profile-report" | "--window" => {
                let value = args.next().ok_or("Missing prototype option value")?;
                match flag.as_str() {
                    "--window" => {
                        resolution = value
                            .split_once('x')
                            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                            .filter(|&(w, h): &(u32, u32)| {
                                (640..=7680).contains(&w) && (360..=4320).contains(&h)
                            })
                            .ok_or("--window expects WIDTHxHEIGHT")?
                    }
                    "--asset-root" => root = Some(PathBuf::from(value)),
                    "--profile" => {
                        seconds = Some(
                            value
                                .parse::<f32>()
                                .ok()
                                .filter(|seconds| (1.0..=120.0).contains(seconds))
                                .ok_or("--profile expects 1 to 120 seconds")?,
                        )
                    }
                    _ => report = Some(PathBuf::from(value)),
                }
            }
            _ => return Err("Unknown prototype option".to_owned()),
        }
    }
    let profile = match (seconds, report) {
        (Some(seconds), Some(report)) => Some(prototype::ProfileOptions {
            seconds,
            report,
            orbit,
        }),
        (None, None) if !orbit => None,
        _ => return Err("--profile and --profile-report go together".to_owned()),
    };
    let root = asset_root(root)?;
    prototype::run(
        root.to_string_lossy().into_owned(),
        profile,
        resolution,
        fullscreen,
    )
}

fn run_game(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut endpoint = game::DEFAULT_ENDPOINT.to_owned();
    let mut token_file = None;
    let mut explicit_root = None;
    let mut options = game::GameOptions::default();
    let (mut seconds, mut report, mut walk) = (None, None, false);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--fullscreen" => {
                options.fullscreen = true;
                continue;
            }
            "--profile-walk" => {
                walk = true;
                continue;
            }
            "--farm" => {
                options.farm = true;
                continue;
            }
            "--ride-demo" => {
                options.ride_demo = true;
                continue;
            }
            "--diagnostics" => {
                options.diagnostics = true;
                continue;
            }
            _ => {}
        }
        let value = args.next().ok_or("Missing game option value")?;
        match flag.as_str() {
            "--connect" => endpoint = value,
            "--token-file" => token_file = Some(PathBuf::from(value)),
            "--asset-root" => explicit_root = Some(PathBuf::from(value)),
            "--profile" => {
                seconds = Some(
                    value
                        .parse::<f32>()
                        .ok()
                        .filter(|seconds| (1.0..=120.0).contains(seconds))
                        .ok_or("--profile expects 1 to 120 seconds")?,
                )
            }
            "--profile-report" => report = Some(PathBuf::from(value)),
            "--outpost-tour" => options.outpost_tour = Some(PathBuf::from(value)),
            "--profile-still" => options.still = Some(PathBuf::from(value)),
            "--terrain" => {
                options.terrain = ["A", "B", "C"]
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(&value))
                    .ok_or("--terrain expects A, B or C")?
            }
            _ => return Err("Unknown game option".to_owned()),
        }
    }
    options.profile = match (seconds, report) {
        (Some(seconds), Some(report)) => Some(tbg_world_client::profile::ProfileOptions {
            seconds,
            report,
            orbit: walk,
        }),
        (None, None) if !walk => None,
        _ => return Err("--profile and --profile-report go together".to_owned()),
    };
    let credential = read_credential(&token_file.ok_or("Choose a local credential file")?)?;
    let root = asset_root(explicit_root)?;
    game::run(
        endpoint,
        credential,
        root.to_string_lossy().into_owned(),
        options,
    )
    .map_err(str::to_owned)
}

fn read_credential(path: &Path) -> Result<[u8; 32], &'static str> {
    let mut text = String::new();
    File::open(path)
        .map_err(|_| "Credential file could not be opened")?
        .take(67)
        .read_to_string(&mut text)
        .map_err(|_| "Credential file could not be read")?;
    if text.len() > 66 {
        return Err("Credential file has an invalid size");
    }
    game::parse_credential(&text).ok_or("Credential file has an invalid format")
}
