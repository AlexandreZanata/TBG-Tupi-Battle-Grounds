//! Native-only landscape stills (`TBG_LANDSCAPE_SNAP_DIR`, ADR-0068): third person, the four
//! horizons at eye height, the nearest bound looking out, a grazing relief view and an aerial
//! overview of the region, then exit. Installed only when the variable is set.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    assets::{AssetCatalog, CatalogState},
    game::{
        ClientStatus, GameCatalog, GameFrame, avatar::CameraOverride, world_dressing::Dressing,
    },
};

/// Seconds after the region is active before the first still, so props and LODs settle.
const SETTLE_S: f32 = 7.0;
/// Seconds each view holds before its still, so temporal anti-aliasing converges.
const HOLD_S: f32 = 1.2;
const EYE_M: f32 = 1.62;
/// The horizon views stand this far ahead of the avatar, clear of its own mount.
const AHEAD_M: f32 = 4.5;

#[derive(Clone, Copy, Debug)]
enum View {
    Third,
    Horizon(f32),
    Edge,
    Relief,
    Aerial,
}

const VIEWS: [(&str, View); 8] = [
    ("01-third", View::Third),
    ("02-first-north", View::Horizon(0.0)),
    ("03-first-east", View::Horizon(90.0)),
    ("04-first-south", View::Horizon(180.0)),
    ("05-first-west", View::Horizon(270.0)),
    ("06-edge", View::Edge),
    ("07-relief", View::Relief),
    ("08-aerial", View::Aerial),
];

#[derive(Resource)]
pub(in crate::game) struct LandscapeCapture {
    dir: PathBuf,
    active_since: Option<f32>,
    view: usize,
    view_since: f32,
    shot: bool,
}

impl LandscapeCapture {
    pub(in crate::game) fn from_env() -> Option<Self> {
        // The directory must exist: the capture rig creates it, the frame never touches disk.
        let dir = std::env::var_os("TBG_LANDSCAPE_SNAP_DIR").map(PathBuf::from)?;
        Some(Self {
            dir,
            active_since: None,
            view: 0,
            view_since: 0.0,
            shot: false,
        })
    }
}

/// Look along a compass bearing (0 north = +z, 90 east = +x), pitched by `pitch_deg`.
fn looking(from: Vec3, bearing_deg: f32, pitch_deg: f32) -> Transform {
    let (b, p) = (bearing_deg.to_radians(), pitch_deg.to_radians());
    let direction = Vec3::new(b.sin() * p.cos(), p.sin(), b.cos() * p.cos());
    Transform::from_translation(from).looking_to(direction, Vec3::Y)
}

fn bearing(direction: Vec2) -> f32 {
    direction.x.atan2(direction.y).to_degrees()
}

fn camera_for(view: View, at: Vec2, ground: &Dressing) -> Option<Transform> {
    let height = |p: Vec2| ground.height_at(p).unwrap_or(0.0);
    let bounds = ground.bounds()?;
    let eye = |p: Vec2| p.extend(height(p) + EYE_M).xzy();
    Some(match view {
        View::Third => return None,
        View::Horizon(deg) => {
            let r = deg.to_radians();
            let ahead = at + Vec2::new(r.sin(), r.cos()) * AHEAD_M;
            looking(eye(ahead), deg, -1.5)
        }
        View::Edge => {
            // The nearest bound, three metres inside it, looking straight out.
            let sides = [
                (at.x - bounds.min.x, Vec2::NEG_X),
                (bounds.max.x - at.x, Vec2::X),
                (at.y - bounds.min.y, Vec2::NEG_Y),
                (bounds.max.y - at.y, Vec2::Y),
            ];
            let (gap, out) = sides
                .into_iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, Vec2::X));
            let stand = at + out * (gap - 3.0).max(0.0);
            looking(eye(stand), bearing(out), 1.0)
        }
        View::Relief => {
            let toward = (bounds.center() - at).normalize_or(Vec2::Y);
            let from = at - toward * 4.0;
            looking(from.extend(height(from) + 2.4).xzy(), bearing(toward), -7.0)
        }
        View::Aerial => {
            let toward = (bounds.center() - at).normalize_or(Vec2::Y);
            let from = at - toward * 26.0;
            looking(
                from.extend(height(from) + 24.0).xzy(),
                bearing(toward),
                -24.0,
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    assets: Res<AssetCatalog>,
    ground: Res<Dressing>,
    mut camera: ResMut<CameraOverride>,
    mut cap: ResMut<LandscapeCapture>,
    mut photo: ResMut<crate::photo::PhotoMode>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let active = frame.status == ClientStatus::Active
        && frame.region_id.is_some()
        && !matches!(assets.state(), CatalogState::Loading)
        && ground.height_at(Vec2::ZERO).is_some();
    let Some(since) = cap.active_since else {
        if active {
            cap.active_since = Some(now);
        } else if now > 90.0 {
            exit.write(AppExit::error());
        }
        return;
    };
    if now - since < SETTLE_S {
        return;
    }
    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let at = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
    let Some(&(name, view)) = VIEWS.get(cap.view) else {
        camera.0 = None;
        exit.write(AppExit::Success);
        return;
    };
    if cap.view_since == 0.0 {
        photo.engage(&mut commands);
        camera.0 = camera_for(view, at, &ground);
        cap.view_since = now;
        cap.shot = false;
        return;
    }
    if !cap.shot && now - cap.view_since >= HOLD_S {
        let region = frame
            .region_id
            .and_then(|id| catalog.0.region_by_id(id))
            .map_or("region", |region| region.key());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(cap.dir.join(format!("{region}-{name}.png"))));
        cap.shot = true;
    } else if cap.shot && now - cap.view_since >= HOLD_S + 0.4 {
        cap.view += 1;
        cap.view_since = 0.0;
    }
}
