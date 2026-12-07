//! Capture fixture (`TBG_CHRONICLES_DEMO=1`): plays a tiny stand-in authority so the journal,
//! dialogue, tracker, markers, trail and toasts can be rendered before the server stream lands.
//! Its views enter through `ClientSync::receive`, the path a server message takes. Never installed
//! in a normal session; it computes nothing a real client would.

use bevy::prelude::*;
use tbg_world_protocol::{
    ChronicleAction, ChronicleActiveRow, ChronicleCampaign, ChronicleMarkerRow, ChronicleNotice,
    ChronicleOfferRow, ChroniclePeriods, ChronicleResult, ChronicleStatus, ChronicleTrustRow,
    ChronicleUiAction, ChroniclesView,
};

use super::{catalog::catalog, state::Chronicles};

const ARUAN: &str = "resident-aruan";
/// A fixed instant inside the demo's day, so the countdowns read the same on every capture.
const DAY_END: u32 = 1_796_688_000;

#[derive(Resource)]
pub(in crate::game) struct Demo {
    outgoing: Vec<ChroniclesView>,
    revision: u64,
    seq: u32,
    wallet: u64,
    tracked: Option<String>,
    active: Vec<ChronicleActiveRow>,
    done: Vec<String>,
    offers: Vec<ChronicleOfferRow>,
    titles: Vec<String>,
    trust: u8,
}

impl Demo {
    pub(in crate::game) fn from_env() -> Option<Self> {
        std::env::var_os("TBG_CHRONICLES_DEMO")?;
        let row = |quest: &str, status, counts: &[u16]| ChronicleActiveRow {
            quest: quest.into(),
            occurrence: 0,
            revision: 1,
            status,
            counts: counts.to_vec(),
        };
        let mut demo = Self {
            outgoing: Vec::new(),
            revision: 10,
            seq: 0,
            wallet: 120,
            tracked: Some("ch01_q04_capybara_pen".into()),
            active: vec![
                row("ch01_q02_gear_and_map", ChronicleStatus::Active, &[1, 0, 0]),
                row("ch01_q03_mount_up", ChronicleStatus::Ready, &[1, 1]),
                row("ch01_q04_capybara_pen", ChronicleStatus::Active, &[2, 1, 0]),
            ],
            done: vec!["ch01_q01_welcome".into()],
            offers: catalog()
                .quests
                .iter()
                .filter(|q| q.is_contract())
                .map(|q| ChronicleOfferRow {
                    quest: q.id.clone(),
                    expires_unix: if q.repeat == "weekly" {
                        DAY_END + 4 * 86_400
                    } else {
                        DAY_END
                    },
                })
                .take(5)
                .collect(),
            titles: Vec::new(),
            trust: 15,
        };
        demo.push(Vec::new(), None);
        Some(demo)
    }

    /// Seconds since the epoch the demo's countdowns are measured from (`DAY_END` minus 5 h 42 min).
    pub(in crate::game) fn now_unix() -> u32 {
        DAY_END - (5 * 3600 + 42 * 60)
    }

    pub(in crate::game) fn has_views(&self) -> bool {
        !self.outgoing.is_empty()
    }

    pub(in crate::game) fn take_views(&mut self) -> Vec<ChroniclesView> {
        std::mem::take(&mut self.outgoing)
    }

    fn markers(&self) -> Vec<ChronicleMarkerRow> {
        let ready = self
            .active
            .iter()
            .any(|r| r.status == ChronicleStatus::Ready);
        let marker = if ready {
            5
        } else if !self.offers.is_empty() {
            4
        } else {
            1
        };
        vec![
            ChronicleMarkerRow {
                npc: ARUAN.into(),
                marker,
            },
            ChronicleMarkerRow {
                npc: "resident-explorer-lodge".into(),
                marker: 2,
            },
            ChronicleMarkerRow {
                npc: "resident-training-ground".into(),
                marker: 3,
            },
            ChronicleMarkerRow {
                npc: "resident-explorer-bank".into(),
                marker: 6,
            },
        ]
    }

    fn notice(&mut self, kind: u8, quest: &str, data: u32) -> ChronicleNotice {
        self.seq += 1;
        ChronicleNotice {
            seq: self.seq,
            kind,
            quest: quest.into(),
            data,
        }
    }

    fn push(&mut self, notices: Vec<ChronicleNotice>, wallet: Option<u64>) {
        self.revision += 1;
        self.outgoing.push(ChroniclesView {
            revision: self.revision,
            result: ChronicleResult::Applied,
            full: true,
            campaign: ChronicleCampaign::Started,
            tracked: self.tracked.clone(),
            active: self.active.clone(),
            closed: Vec::new(),
            done: self.done.clone(),
            offers: self.offers.clone(),
            trust: vec![ChronicleTrustRow {
                npc: ARUAN.into(),
                percent: self.trust,
            }],
            titles: self.titles.clone(),
            markers: self.markers(),
            notices,
            periods: ChroniclePeriods {
                now_unix: Self::now_unix(),
                day_end_unix: DAY_END,
                week_end_unix: DAY_END + 4 * 86_400,
                daily_paid: 35,
                weekly_paid: 120,
            },
            wallet_balance: wallet,
        });
    }

    /// Answer an intention as the authority would for this fixed scenario.
    pub(in crate::game) fn react(&mut self, action: &ChronicleAction, journal: &Chronicles) {
        let _ = journal;
        match action {
            ChronicleAction::Inspect => self.push(Vec::new(), None),
            ChronicleAction::Track { quest } => {
                self.tracked = quest.clone();
                self.push(Vec::new(), None);
            }
            ChronicleAction::Accept { quest } => {
                self.offers.retain(|o| &o.quest != quest);
                let objectives = catalog().quest(quest).map_or(0, |q| q.objectives().count());
                self.active.push(ChronicleActiveRow {
                    quest: quest.clone(),
                    occurrence: 0,
                    revision: 1,
                    status: ChronicleStatus::Active,
                    counts: vec![0; objectives],
                });
                let notice = self.notice(1, quest, 0);
                self.push(vec![notice], None);
            }
            ChronicleAction::Claim { quest } => self.claim(quest),
            ChronicleAction::Abandon { quest } => {
                self.active.retain(|r| &r.quest != quest);
                let notice = self.notice(6, quest, 0);
                self.push(vec![notice], None);
            }
            ChronicleAction::Ui { action } => self.ui(*action),
            ChronicleAction::Talk { .. }
            | ChronicleAction::Deliver { .. }
            | ChronicleAction::Ack { .. } => {}
        }
    }

    fn claim(&mut self, quest: &str) {
        let Some(at) = self
            .active
            .iter()
            .position(|r| r.quest == quest && r.status == ChronicleStatus::Ready)
        else {
            return;
        };
        self.active.remove(at);
        self.done.push(quest.to_owned());
        let rewards = catalog().quest(quest).map(|q| q.rewards.clone());
        let coins = rewards.as_ref().map_or(0, |r| r.coins);
        let points: u8 = rewards
            .as_ref()
            .map_or(0, |r| r.trust.iter().map(|t| t.points).sum());
        for title in rewards.iter().flat_map(|r| r.titles.iter()) {
            if !self.titles.contains(title) {
                self.titles.push(title.clone());
            }
        }
        self.wallet += u64::from(coins);
        self.trust = self.trust.saturating_add(points).min(100);
        let claimed = self.notice(5, quest, coins);
        let trust = self.notice(8, quest, u32::from(self.trust));
        self.push(vec![claimed, trust], Some(self.wallet));
    }

    fn ui(&mut self, action: ChronicleUiAction) {
        let mut progressed = None;
        for row in &mut self.active {
            let Some(quest) = catalog().quest(&row.quest) else {
                continue;
            };
            for (i, (_, o)) in quest.objectives().enumerate() {
                if o.kind == "ui_action" && o.target == action.target() && row.counts[i] == 0 {
                    row.counts[i] = 1;
                    progressed = Some(row.quest.clone());
                }
            }
        }
        if let Some(quest) = progressed {
            let notice = self.notice(2, &quest, 0);
            self.push(vec![notice], None);
        }
    }
}
