//! The current region's ranch in client terms (ADR-0051, ADR-0052): every exhibit slot, whether
//! it shows the authority's stock or a working pen's own animal, where that animal may wander,
//! and every worker's round, in metres.

use bevy::prelude::*;
use tbg_world_core::content::{
    ExhibitFamily, ExhibitPen, PenPurpose, PenStatus, RanchWorker, RegionDefinition, WorkerRole,
};

use super::rounds::Stop;

const CM: f32 = 0.01;

pub(super) struct Exhibit {
    pub(super) pen: usize,
    pub(super) key: String,
    pub(super) family: ExhibitFamily,
    pub(super) purpose: PenPurpose,
    pub(super) status: PenStatus,
    /// A working pen's own animal (training, recovery). `None` for exhibit pens, which show
    /// the listed individual standing in the slot, and for pens waiting for their family.
    pub(super) model: Option<String>,
    /// An open exhibit pen: the slot shows the authority's stock, or stands empty.
    pub(super) stocked: bool,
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
        ExhibitFamily::Tyrannosaurus | ExhibitFamily::Brontosaurus => {
            family.titan_turn_clearance_cm().unwrap_or_default() as f32 * CM
        }
    }
}

/// A working pen's own animal. Exhibit pens never invent one: they show real stock.
fn model(pen: &ExhibitPen, family: ExhibitFamily) -> Option<String> {
    match (family, pen.purpose()) {
        (ExhibitFamily::Raptor, PenPurpose::Training) => Some("raptor_agile".to_owned()),
        (ExhibitFamily::Raptor, PenPurpose::Recovery) => Some("raptor_robust".to_owned()),
        _ => None,
    }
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

pub(super) fn site(region: &RegionDefinition) -> Option<Site> {
    let ranch = region.ranch()?;
    let mut exhibits = Vec::new();
    for (index, pen) in ranch.pens().iter().enumerate() {
        if pen.status() != PenStatus::Open {
            continue;
        }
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
        let stocked = pen.purpose() == PenPurpose::Exhibit && pen.status() == PenStatus::Open;
        for slot in pen.slots() {
            let home = meters(slot.position());
            exhibits.push(Exhibit {
                pen: index,
                key: slot.key().to_owned(),
                family,
                purpose: pen.purpose(),
                status: pen.status(),
                model: model(pen, family),
                stocked,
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
        let catalog = tbg_world_core::content::Catalog::shipped().unwrap();
        let city = catalog.region("capital").unwrap();
        let site = site(city).expect("the capital has the ranch");
        let working = site.exhibits.iter().filter(|e| e.model.is_some()).count();
        assert_eq!(working, 2, "the training and recovery raptors");
        // RANCH-A1 and ADR-0052: the seven open families' slots show only authoritative stock.
        let stocked: Vec<&str> = site
            .exhibits
            .iter()
            .filter(|e| e.stocked)
            .map(|e| e.key.as_str())
            .collect();
        assert_eq!(stocked.len(), 15, "{stocked:?}");
        for exhibit in &site.exhibits {
            assert!(!(exhibit.stocked && exhibit.model.is_some()));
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
        assert_eq!(site.hands.len(), 7);
    }
}
