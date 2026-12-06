use super::{Ask, Candidate, Offer, Weight};
use crate::rng::Rng;

const RECENT: usize = 12;
const SHOWN_LATELY: i32 = 10;
const TAKEN_LATELY: i32 = 16;

fn score(candidate: &Candidate, ask: &Ask) -> u32 {
    let technique = candidate.offer.technique;
    let recent = ask.history.shown.iter().rev().take(RECENT);
    let lately = recent.filter(|shown| shown.technique == technique).count();
    let lately = i32::try_from(lately).unwrap_or(i32::MAX);
    let taken = ask.history.shown.iter().any(|shown| shown.technique == technique && shown.taken);
    let novelty = -SHOWN_LATELY.saturating_mul(lately) - if taken { TAKEN_LATELY } else { 0 };
    let base = candidate.fit + i32::from(technique.weight().0) + novelty;
    let style = ask.style.map_or(Weight::NEUTRAL, |style| style.weight(technique));
    let styled = i64::from(base.max(1)) * i64::from(style.0) / i64::from(Weight::NEUTRAL.0);
    u32::try_from(styled).unwrap_or(0).max(1)
}

fn weighted(rng: &mut Rng, scored: &[(u32, Candidate)], allowed: &[usize]) -> Option<usize> {
    let total: u32 = allowed.iter().filter_map(|index| scored.get(*index)).map(|(s, _)| *s).sum();
    let mut target = rng.below(total.max(1));
    allowed.iter().copied().find(|index| {
        let weight = scored.get(*index).map_or(0, |(s, _)| *s);
        if target < weight {
            true
        } else {
            target -= weight;
            false
        }
    })
}

pub(super) fn draw(candidates: Vec<Candidate>, ask: &Ask) -> Vec<Offer> {
    let mut rng = Rng::new(ask.seed);
    let (fresh, seen): (Vec<Candidate>, Vec<Candidate>) =
        candidates.into_iter().partition(|candidate| !ask.history.has_shown(candidate.offer.id));
    let mut scored: Vec<(u32, Candidate)> =
        fresh.into_iter().map(|candidate| (score(&candidate, ask), candidate)).collect();
    let mut picked: Vec<Offer> = Vec::new();
    while picked.len() < ask.count && !scored.is_empty() {
        let new_technique = |c: &Candidate| picked.iter().all(|o| o.technique != c.offer.technique);
        let new_spice = |c: &Candidate| picked.iter().all(|o| o.spice != c.offer.spice);
        let indices = |keep: &dyn Fn(&Candidate) -> bool| -> Vec<usize> {
            scored.iter().enumerate().filter(|(_, (_, c))| keep(c)).map(|(i, _)| i).collect()
        };
        let preferences = [
            indices(&|c| new_technique(c) && new_spice(c)),
            indices(&new_technique),
            indices(&new_spice),
        ];
        let allowed = preferences
            .into_iter()
            .find(|allowed| !allowed.is_empty())
            .unwrap_or_else(|| (0..scored.len()).collect());
        let Some(index) = weighted(&mut rng, &scored, &allowed) else { break };
        picked.push(scored.remove(index).1.offer);
    }
    let last_shown = |candidate: &Candidate| {
        ask.history.shown.iter().rposition(|shown| shown.offer == candidate.offer.id)
    };
    let mut seen = seen;
    seen.sort_by_key(last_shown);
    let missing = ask.count.saturating_sub(picked.len());
    picked.extend(seen.into_iter().take(missing).map(|candidate| candidate.offer));
    picked
}
