//! The current region's ranch in client terms (ADR-0051): every exhibit slot with the animal it
//! shows and where it may wander, and every worker's round, in metres.

use bevy::prelude::*;
use tbg_world_core::content::{
    Catalog, ExhibitFamily, ExhibitPen, PenPurpose, PenStatus, RanchWorker, RegionDefinition,
    WorkerRole,
};

use super::rounds::Stop;

const CM: f32 = 0.01;
/// The starter mount's coats take turns in the raptor pen.
const RAPTOR_COATS: [&str; 3] = ["raptor_forest", "raptor_forest_a", "raptor_forest_c"];

pub(super) struct Exhibit {
    pub(super) pen: usize,
    pub(super) key: String,
    pub(super) family: ExhibitFamily,
    pub(super) purpose: PenPurpose,
    pub(super) status: PenStatus,
    /// The representative animal; `None` while the pen waits for its family.
    pub(super) model: Option<String>,
    pub(super) home: Vec2,
    pub(super) yaw: f32,
    /// Where the body's centre may stand: the authored roam, shrunk so head and tail stay
    /// inside the fence.
    pub(super) area: Rect,
    pub(super) inspect: Vec2,
    /// A fixed post inside the area the animal walks around: the training ring's tethering
    /// post at the ring's centre.
    pub(super) post: Option<Vec2>,
}

pub(super) struct Hand {
    pub(super) name: String,
    pub(super) role: WorkerRole,
    pub(super) model: String,
    pub(super) route: Vec<Stop>,
}

pub(super) struct Site {
    pub(super) exhibits: Vec<Exhibit>,
    pub(super) hands: Vec<Hand>,
}

fn meters(p: tbg_world_core::Position) -> Vec2 {
    Vec2::new(p.x_cm as f32, p.z_cm as f32) * CM
}

fn rect(b: tbg_world_core::content::Bounds) -> Rect {
    Rect::from_corners(meters(b.min()), meters(b.max()))
}

/// Half the body's length plus a hand's width, so the head and tail clear the fence as it turns.
fn reach_m(family: ExhibitFamily) -> f32 {
    match family {
        ExhibitFamily::Raptor => 2.15,
        ExhibitFamily::Carnotaurus => 2.35,
        ExhibitFamily::Ankylosaurus => 2.0,
        ExhibitFamily::Parasaurolophus | ExhibitFamily::Triceratops => 2.6,
    }
}

fn model(catalog: &Catalog, pen: &ExhibitPen, family: ExhibitFamily, n: usize) -> Option<String> {
    if pen.status() != PenStatus::Open {
        return None;
    }
    let model = match (family, pen.purpose()) {
        (ExhibitFamily::Raptor, PenPurpose::Training) => "raptor_agile".to_owned(),
        (ExhibitFamily::Raptor, PenPurpose::Recovery) => "raptor_robust".to_owned(),
        (ExhibitFamily::Raptor, _) => RAPTOR_COATS[n % RAPTOR_COATS.len()].to_owned(),
        (family, _) => {
            let prefix = family.stable_prefix()?;
            let coats: Vec<_> = catalog
                .mount()
                .stable_mounts()
                .iter()
                .filter(|m| m.key().starts_with(prefix))
                .collect();
            coats.get(n % coats.len().max(1))?.key().replace('-', "_")
        }
    };
    Some(model)
}

fn wander_area(roam: Rect, footprint: Option<Rect>, family: ExhibitFamily, home: Vec2) -> Rect {
    let Some(footprint) = footprint else {
        return Rect::from_center_size(home, Vec2::ZERO);
    };
    let inner = footprint.inflate(-reach_m(family));
    let area = roam.intersect(inner);
    if area.is_empty() {
        Rect::from_center_size(home, Vec2::ZERO)
    } else {
        area
    }
}

fn hand(worker: &RanchWorker) -> Hand {
    Hand {
        name: worker.name().to_owned(),
        role: worker.role(),
        model: worker.model().to_owned(),
        route: worker
            .route()
            .iter()
            .map(|stop| Stop {
                at: meters(stop.position()),
                task: stop.task(),
                seconds: f32::from(stop.seconds()),
            })
            .collect(),
    }
}

pub(super) fn site(region: &RegionDefinition, catalog: &Catalog) -> Option<Site> {
    let ranch = region.ranch()?;
    let mut exhibits = Vec::new();
    for (index, pen) in ranch.pens().iter().enumerate() {
        let Some(family) = pen.family() else {
            continue;
        };
        let structure = region
            .structures()
            .iter()
            .find(|s| s.key() == pen.structure_key());
        let footprint = structure.and_then(|s| s.footprint()).map(rect);
        let post = structure
            .filter(|_| pen.purpose() == PenPurpose::Training)
            .map(|s| meters(s.position()));
        for (n, slot) in pen.slots().iter().enumerate() {
            let home = meters(slot.position());
            exhibits.push(Exhibit {
                pen: index,
                key: slot.key().to_owned(),
                family,
                purpose: pen.purpose(),
                status: pen.status(),
                model: model(catalog, pen, family, n),
                home,
                yaw: f32::from(slot.yaw_deg()).to_radians(),
                area: wander_area(rect(slot.roam()), footprint, family, home),
                inspect: meters(slot.inspection_point()),
                post,
            });
        }
    }
    let hands = ranch.workers().iter().map(hand).collect();
    Some(Site { exhibits, hands })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranch_a3_every_shown_animal_fits_inside_its_fence() {
        let catalog = Catalog::shipped().unwrap();
        let city = catalog.region("capital").unwrap();
        let site = site(city, &catalog).expect("the capital has the ranch");
        let shown: Vec<_> = site.exhibits.iter().filter(|e| e.model.is_some()).collect();
        assert_eq!(
            shown.len(),
            9,
            "raptors, carnotaurs, ankylosaurs, training and recovery"
        );
        for exhibit in &site.exhibits {
            assert_eq!(exhibit.model.is_some(), exhibit.status == PenStatus::Open);
            assert!(exhibit.area.contains(exhibit.home), "{} home", exhibit.key);
            assert!(
                exhibit.area.width() >= 1.0,
                "{} has room to walk",
                exhibit.key
            );
            if let Some(post) = exhibit.post {
                assert!(
                    exhibit.home.distance(post) >= 3.2,
                    "{} rests clear of the post",
                    exhibit.key
                );
            }
        }
        assert_eq!(site.hands.len(), 5);
    }
}
