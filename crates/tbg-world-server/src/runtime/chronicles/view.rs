//! Builds the private `ChroniclesView` (`ADR-0067` §6, W-02..W-04): the full journal on login
//! and `Inspect`, otherwise a patch of what changed since the last push. Every list is clipped
//! to its wire bound, so a frame never exceeds the private-view limit.

use std::collections::BTreeMap;

use tbg_world_backend::content::{Availability, BackendCatalog, QuestDef, RepeatPolicy};
use tbg_world_backend::quests::{CampaignState, Periods, QuestProgress, QuestStatus};
use tbg_world_protocol::{
    ChronicleActiveRow, ChronicleCampaign, ChronicleMarkerRow, ChronicleNotice, ChronicleOfferRow,
    ChroniclePeriods, ChronicleResult, ChronicleStatus, ChronicleTrustRow, ChroniclesView,
    MAX_CHRONICLE_ACTIVE, MAX_CHRONICLE_LIST, MAX_CHRONICLE_MARKERS, MAX_CHRONICLE_NOTICES,
    MAX_CHRONICLE_TITLES, MAX_CHRONICLE_TRUST,
};
use tokio::time::Instant;

use super::resident::ResidentChronicles;

fn campaign(state: CampaignState) -> ChronicleCampaign {
    match state {
        CampaignState::Pending => ChronicleCampaign::Pending,
        CampaignState::Started => ChronicleCampaign::Started,
        CampaignState::Optional => ChronicleCampaign::Optional,
    }
}

/// Counts in objective catalog order: steps first, then objectives within a step (W-03).
pub(super) fn row(def: &QuestDef, progress: &QuestProgress) -> ChronicleActiveRow {
    ChronicleActiveRow {
        quest: progress.quest_id.clone(),
        occurrence: progress.occurrence,
        revision: progress.revision.max(1),
        status: if progress.status == QuestStatus::Ready {
            ChronicleStatus::Ready
        } else {
            ChronicleStatus::Active
        },
        counts: def
            .objectives()
            .map(|(_, o)| progress.count(&o.id).min(u32::from(u16::MAX)) as u16)
            .collect(),
    }
}

fn unix_end(periods: Periods, repeat: RepeatPolicy) -> u32 {
    u32::try_from(periods.ends_at(repeat)).unwrap_or(u32::MAX)
}

/// Quests the explorer may accept now: unlocked one-time quests and the drawn contracts.
pub(super) fn offers(
    catalog: &BackendCatalog,
    r: &ResidentChronicles,
    periods: Periods,
) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for def in catalog.quests.values() {
        if def.availability != Availability::Live || !r.quests.can_offer(def) {
            continue;
        }
        if def.is_contract() {
            if !r.contracts.contains(&def.id)
                || r.quests.is_claimed(&def.id, periods.occurrence(def.repeat))
            {
                continue;
            }
            out.push((def.id.clone(), unix_end(periods, def.repeat)));
        } else {
            out.push((def.id.clone(), 0));
        }
        if out.len() == MAX_CHRONICLE_LIST {
            break;
        }
    }
    out
}

fn done_ids(catalog: &BackendCatalog, r: &ResidentChronicles, periods: Periods) -> Vec<String> {
    let mut out: Vec<String> = r
        .quests
        .done
        .iter()
        .filter(|(quest, occurrence)| {
            catalog.quests.get(quest).is_some_and(|def| {
                *occurrence == 0 || *occurrence == periods.occurrence(def.repeat)
            })
        })
        .map(|(quest, _)| quest.clone())
        .collect();
    out.dedup();
    out.truncate(MAX_CHRONICLE_LIST);
    out
}

fn markers(
    catalog: &BackendCatalog,
    r: &mut ResidentChronicles,
    now: Instant,
) -> BTreeMap<String, u8> {
    let recent = r.recently_done(now);
    r.quests
        .markers(catalog, &r.contracts, &recent)
        .into_iter()
        .map(|(npc, marker)| (npc, marker as u8))
        .take(MAX_CHRONICLE_MARKERS)
        .collect()
}

/// Builds the next view and records what the client now holds.
pub(super) fn build(
    catalog: &BackendCatalog,
    r: &mut ResidentChronicles,
    periods: Periods,
    full: bool,
    now: Instant,
) -> ChroniclesView {
    let (result, wallet_balance) = r.result.take().unwrap_or((ChronicleResult::Ready, None));
    let markers_now = markers(catalog, r, now);
    let offers_now = offers(catalog, r, periods);
    let trust_now: BTreeMap<String, u8> = r
        .quests
        .trust
        .iter()
        .take(MAX_CHRONICLE_TRUST)
        .map(|(npc, p)| (npc.clone(), *p))
        .collect();
    let active_ids: Vec<String> = if full {
        r.quests.active.keys().cloned().collect()
    } else {
        r.changed
            .iter()
            .filter(|id| r.quests.active.contains_key(id.as_str()))
            .cloned()
            .collect()
    };
    let active: Vec<ChronicleActiveRow> = active_ids
        .iter()
        .filter_map(|id| {
            let progress = r.quests.active.get(id)?;
            Some(row(catalog.quests.get(id)?, progress))
        })
        .take(MAX_CHRONICLE_ACTIVE)
        .collect();
    let closed: Vec<String> = if full {
        Vec::new()
    } else {
        r.changed
            .iter()
            .filter(|id| !r.quests.active.contains_key(id.as_str()))
            .take(MAX_CHRONICLE_LIST)
            .cloned()
            .collect()
    };
    let done = if full {
        done_ids(catalog, r, periods)
    } else {
        let mut ids = std::mem::take(&mut r.new_done);
        ids.truncate(MAX_CHRONICLE_LIST);
        ids
    };
    let trust: Vec<ChronicleTrustRow> = trust_now
        .iter()
        .filter(|(npc, p)| full || r.sent_trust.get(*npc) != Some(*p))
        .map(|(npc, p)| ChronicleTrustRow {
            npc: npc.clone(),
            percent: *p,
        })
        .collect();
    let titles: Vec<String> = r
        .quests
        .titles
        .iter()
        .filter(|t| full || !r.sent_titles.contains(*t))
        .take(MAX_CHRONICLE_TITLES)
        .cloned()
        .collect();
    let mut marker_rows: Vec<ChronicleMarkerRow> = markers_now
        .iter()
        .filter(|(npc, m)| full || r.sent_markers.get(*npc) != Some(*m))
        .map(|(npc, m)| ChronicleMarkerRow {
            npc: npc.clone(),
            marker: *m,
        })
        .collect();
    if !full {
        // A marker that disappeared is cleared with `0`.
        marker_rows.extend(
            r.sent_markers
                .keys()
                .filter(|npc| !markers_now.contains_key(*npc))
                .map(|npc| ChronicleMarkerRow {
                    npc: npc.clone(),
                    marker: 0,
                }),
        );
        marker_rows.truncate(MAX_CHRONICLE_MARKERS);
    }
    let sent_notice = if full { 0 } else { r.sent_notice };
    let notices: Vec<ChronicleNotice> = r
        .quests
        .notices
        .iter()
        .filter(|n| n.seq > sent_notice)
        .take(MAX_CHRONICLE_NOTICES)
        .map(|n| ChronicleNotice {
            seq: n.seq,
            kind: n.kind as u8,
            quest: n.quest.clone(),
            data: n.data,
        })
        .collect();
    let view = ChroniclesView {
        revision: r.quests.revision.saturating_add(1).max(1),
        result,
        full,
        campaign: campaign(r.campaign()),
        tracked: r.quests.tracked.clone(),
        active,
        closed,
        done,
        offers: offers_now
            .iter()
            .map(|(quest, expires_unix)| ChronicleOfferRow {
                quest: quest.clone(),
                expires_unix: *expires_unix,
            })
            .collect(),
        trust,
        titles,
        markers: marker_rows,
        notices,
        periods: ChroniclePeriods {
            now_unix: u32::try_from(super::unix_s()).unwrap_or(u32::MAX),
            day_end_unix: unix_end(periods, RepeatPolicy::Daily),
            week_end_unix: unix_end(periods, RepeatPolicy::Weekly),
            daily_paid: r.paid(RepeatPolicy::Daily),
            weekly_paid: r.paid(RepeatPolicy::Weekly),
        },
        wallet_balance,
    };
    // Bookkeeping: the client now holds exactly this state.
    r.changed.clear();
    if full {
        r.new_done.clear();
    }
    r.sent_markers = markers_now;
    r.sent_trust = trust_now;
    r.sent_titles = r.quests.titles.clone();
    if let Some(last) = r.quests.notices.back() {
        r.sent_notice = r.sent_notice.max(last.seq);
    }
    r.sent_revision = r.quests.revision;
    r.full_due = false;
    view
}

/// Whether anything the client sees changed since the last push. Offers and markers derive
/// from the journal, so its revision covers them; period rollovers set `full_due`.
pub(super) fn due(r: &ResidentChronicles, now: Instant) -> bool {
    r.full_due
        || r.result.is_some()
        || !r.changed.is_empty()
        || !r.new_done.is_empty()
        || r.sent_revision != r.quests.revision
        || r.quests
            .notices
            .back()
            .is_some_and(|n| n.seq > r.sent_notice)
        || r.recent.front().is_some_and(|(_, at)| {
            now.saturating_duration_since(*at) >= super::resident::RECENT_FOR
        })
}
