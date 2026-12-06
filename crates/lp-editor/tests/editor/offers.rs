use lp_model::TrackRole;
use std::collections::BTreeSet;
use std::sync::Arc;

use lp_editor::Entropy;
use lp_editor::protocol::{
    Action, Event, HitChange, OfferPlace, OfferView, OfferWrites, Offers, ParamAddress, TemplateId,
    TurnId,
};
use lp_model::{ChordQuality, Condition, ParamId, PatternId, PitchClass, Project, TrackId};

use crate::support::{Disk, Rig};

const KIT: TrackId = TrackId(0);
const A: PatternId = PatternId(0);

fn new_song_at(now_ms: u64) -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::Tick { now_ms });
    rig.act(Action::NewSong);
    rig
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn offers(rig: &Rig) -> Offers {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Offers(offers) => Some(offers),
            _ => None,
        })
        .expect("an open song has offers")
}

fn lane(rig: &Rig, place: OfferPlace) -> Vec<OfferView> {
    offers(rig)
        .lanes
        .into_iter()
        .find(|lane| lane.place == place)
        .map_or_else(Vec::new, |lane| lane.offers)
}

fn chord(step: u16, root: PitchClass, quality: ChordQuality) -> Action {
    Action::PutChord { step, root, quality, bass: None }
}

fn take(offer: &OfferView) -> Action {
    offer.action.clone()
}

#[test]
fn a_blank_song_offers_a_few_progressions_each_saying_what_it_is_and_why() {
    let rig = new_song_at(0);
    let chords = lane(&rig, OfferPlace::Chords);
    assert_eq!(chords.len(), 3);
    for offer in &chords {
        assert!(!offer.technique.is_empty() && !offer.plain.is_empty(), "{offer:?}");
        assert!(!offer.reason.contains('{') && offer.reason.len() > 20, "{}", offer.reason);
        assert!(offer.reason.contains('C'), "a blank lane's reason names home: {}", offer.reason);
        assert!(matches!(offer.writes, OfferWrites::Chords { .. }));
        assert_eq!(
            offer.action,
            Action::TakeOffer { place: OfferPlace::Chords, offer: offer.offer }
        );
    }
    let spices: BTreeSet<_> = chords.iter().map(|offer| offer.spice).collect();
    assert!(spices.len() >= 2, "{spices:?}");
    assert_ne!(lane(&rig, OfferPlace::Scale).len(), 0);
    assert_eq!(lane(&rig, OfferPlace::Drums { track: KIT }), [], "no beat, no fills");
}

#[test]
fn a_continuation_after_four_chords_fills_the_next_four_bars() {
    let mut rig = new_song_at(0);
    let progression = lane(&rig, OfferPlace::Chords)
        .into_iter()
        .find(|offer| matches!(&offer.writes, OfferWrites::Chords { chords, .. } if chords.len() == 4))
        .expect("a four-chord progression for a blank song");
    assert_eq!(rig.rejection(take(&progression)), None);
    assert_eq!(doc(&rig).patterns[A.index()].bars, 4);
    let mut continuations = 0;
    for _ in 0..12 {
        for offer in lane(&rig, OfferPlace::Chords) {
            let OfferWrites::Chords { chords, bars } = &offer.writes else { continue };
            if chords.len() < 2 {
                continue;
            }
            continuations += 1;
            assert!(*bars >= 8, "{} gives {bars} bars: {:?}", offer.technique, offer.summary);
        }
        rig.act(Action::MoreOffers { place: OfferPlace::Chords });
    }
    assert_ne!(continuations, 0);
}

#[test]
fn an_offer_is_heard_over_the_loop_without_touching_the_song_and_taken_as_one_undo() {
    let mut rig = new_song_at(0);
    let before = doc(&rig);
    let offer = lane(&rig, OfferPlace::Chords).remove(0);
    let events = rig.events(Action::Audition { action: Box::new(take(&offer)) });
    let audition = events.iter().find_map(|event| match event {
        Event::Transport(transport) => transport.audition.clone(),
        _ => None,
    });
    assert_eq!(audition.as_deref(), Some(&take(&offer)));
    assert_eq!(doc(&rig), before);
    assert_eq!(rig.rejection(take(&offer)), None);
    let after = doc(&rig);
    let OfferWrites::Chords { chords, bars } = &offer.writes else { panic!() };
    assert_eq!(after.patterns[A.index()].chords.len(), chords.len());
    assert_eq!(after.patterns[A.index()].bars, *bars);
    assert_eq!(
        after.patterns[A.index()].chords.iter().map(|c| c.step).collect::<Vec<_>>(),
        chords.iter().map(|c| c.step).collect::<Vec<_>>()
    );
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn offers_name_the_chords_the_person_wrote() {
    let mut rig = new_song_at(0);
    rig.act(chord(0, PitchClass::A, ChordQuality::Minor));
    rig.act(Action::Tick { now_ms: 1 });
    let mut named = 0;
    for offer in lane(&rig, OfferPlace::Chords) {
        assert!(offer.reason.contains("Am"), "{}", offer.reason);
        named += 1;
    }
    assert_eq!(rig.rejection(chord(8, PitchClass::F, ChordQuality::Major)), None);
    let after = lane(&rig, OfferPlace::Chords);
    assert!(named > 0 && !after.is_empty());
    for offer in after {
        assert!(offer.reason.contains("Am") || offer.reason.contains('F'), "{}", offer.reason);
        assert!(
            !matches!(&offer.writes, OfferWrites::Chords { chords, .. } if chords.iter().any(|c| c.step < 16)),
            "never over what is written"
        );
    }
}

#[test]
fn more_never_shows_an_idea_twice_until_every_idea_has_been_shown() {
    let mut rig = new_song_at(0);
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    let mut seen = BTreeSet::new();
    for _ in 0..8 {
        for offer in lane(&rig, OfferPlace::Chords) {
            assert!(seen.insert(offer.summary.clone()), "{} came back", offer.summary);
        }
        rig.act(Action::MoreOffers { place: OfferPlace::Chords });
    }
}

#[test]
fn turning_a_knob_keeps_the_offers_as_they_are() {
    let mut rig = new_song_at(0);
    let shown = offers(&rig);
    let address = ParamAddress::TrackMix { track: KIT, param: ParamId(0) };
    let events = rig.events(Action::SetParam { address, value: 0.3, gesture_id: None });
    assert!(!events.iter().any(|event| matches!(event, Event::Offers(_))));
    assert_eq!(offers(&rig), shown);
}

fn chord_run(rig: &mut Rig) -> Vec<String> {
    let mut run = Vec::new();
    for _ in 0..3 {
        for offer in lane(rig, OfferPlace::Chords) {
            assert!(offer.reason.contains('C'), "{}", offer.reason);
            run.push(offer.summary);
        }
        rig.act(Action::MoreOffers { place: OfferPlace::Chords });
    }
    run
}

fn first_song_drawn_from(entropy: u64) -> Rig {
    let mut rig = Rig::drawn_from(Entropy(entropy), Disk::default());
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig
}

#[test]
fn twenty_sessions_making_their_first_song_before_the_clock_ticks_give_twenty_different_runs() {
    let runs: BTreeSet<Vec<String>> =
        (0..20_u64).map(|session| chord_run(&mut first_song_drawn_from(session))).collect();
    assert_eq!(runs.len(), 20);
}

#[test]
fn the_same_random_bits_make_the_same_new_song_whatever_the_clock_says() {
    let mut early = first_song_drawn_from(0x5eed);
    let mut late = Rig::drawn_from(Entropy(0x5eed), Disk::default());
    late.act(Action::EngineReady);
    late.act(Action::Tick { now_ms: 1_700_000_000_000 });
    late.act(Action::NewSong);
    assert_eq!(doc(&early).seed, doc(&late).seed);
    assert_eq!(chord_run(&mut early), chord_run(&mut late));
}

#[test]
fn a_song_opened_again_draws_afresh() {
    let mut rig = first_song_drawn_from(0x5eed);
    let song = rig.editor.song().expect("a song is open");
    let first = lane(&rig, OfferPlace::Chords);
    rig.act(Action::CloseSong);
    rig.act(Action::OpenSong { song });
    assert_ne!(lane(&rig, OfferPlace::Chords), first);
}

#[test]
fn a_bass_line_and_a_melody_are_taken_against_the_chords() {
    let mut rig = new_song_at(0);
    rig.act(Action::AddTrack { role: TrackRole::Bass });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    rig.act(chord(8, PitchClass::A, ChordQuality::Minor));
    for (place, track, range) in [
        (OfferPlace::Bass { track: TrackId(1) }, TrackId(1), 28..=52),
        (OfferPlace::Melody { track: TrackId(2) }, TrackId(2), 60..=84),
    ] {
        let before = doc(&rig);
        let offered = lane(&rig, place);
        assert!(!offered.is_empty(), "{place:?}");
        let offer = &offered[0];
        assert!(offer.reason.contains('C') || offer.reason.contains("Am"), "{}", offer.reason);
        let OfferWrites::Notes { notes, .. } = &offer.writes else { panic!() };
        assert!(notes.iter().all(|note| range.contains(&note.pitch)), "{notes:?}");
        assert_eq!(rig.rejection(take(offer)), None);
        let after = doc(&rig);
        let clip = after
            .clip(after.patterns[A.index()].clips[track.index()].expect("a clip"))
            .expect("written");
        assert!(notes.iter().all(|note| clip.lanes[0].contains_key(&note.step)));
        assert_eq!(after.patterns[A.index()].chords, before.patterns[A.index()].chords);
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), before);
    }
}

#[test]
fn a_bass_track_is_offered_bass_lines_and_a_lead_track_melodies() {
    let mut rig = new_song_at(0);
    rig.act(Action::AddTrack { role: TrackRole::Bass });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let places: Vec<OfferPlace> = offers(&rig).lanes.into_iter().map(|lane| lane.place).collect();
    assert!(places.contains(&OfferPlace::Bass { track: TrackId(1) }));
    assert!(!places.contains(&OfferPlace::Melody { track: TrackId(1) }));
    assert!(places.contains(&OfferPlace::Melody { track: TrackId(2) }));
    assert!(!places.contains(&OfferPlace::Bass { track: TrackId(2) }));
}

#[test]
fn a_bass_or_melody_waits_for_chords() {
    let mut rig = new_song_at(0);
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    assert_eq!(lane(&rig, OfferPlace::Bass { track: TrackId(1) }), []);
    assert!(!crowded(&rig, OfferPlace::Bass { track: TrackId(1) }));
}

fn crowded(rig: &Rig, place: OfferPlace) -> bool {
    offers(rig).lanes.into_iter().find(|lane| lane.place == place).is_some_and(|lane| lane.crowded)
}

#[test]
fn a_line_is_offered_whole_or_not_at_all_and_a_full_track_says_so() {
    let mut rig = new_song_at(0);
    rig.act(Action::AddTrack { role: TrackRole::Bass });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let places = [OfferPlace::Bass { track: TrackId(1) }, OfferPlace::Melody { track: TrackId(2) }];
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    rig.act(chord(8, PitchClass::A, ChordQuality::Minor));
    for track in [TrackId(1), TrackId(2)] {
        for step in 0..16 {
            let note = Action::PutNote { track, step, pitch: 64, velocity: None, gesture_id: None };
            assert_eq!(rig.rejection(note), None);
        }
    }
    for place in places {
        assert_eq!(lane(&rig, place), [], "{place:?}");
        assert!(crowded(&rig, place), "{place:?}");
    }
    for track in [TrackId(1), TrackId(2)] {
        for step in 1..16 {
            if step != 8 {
                rig.act(Action::RemoveNote { track, step, pitch: 64, gesture_id: None });
            }
        }
    }
    let kept = [0_u16, 8];
    let mut whole = 0;
    for place in places {
        for _ in 0..4 {
            for offer in lane(&rig, place) {
                let OfferWrites::Notes { notes, .. } = &offer.writes else { panic!() };
                assert!(notes.iter().all(|note| !kept.contains(&note.step)), "{offer:?}");
                whole += 1;
            }
            rig.act(Action::MoreOffers { place });
        }
    }
    assert_ne!(whole, 0, "lines that leave the person's notes alone are still offered");
}

#[test]
fn a_scale_offer_changes_the_key_and_leaves_the_chords_alone() {
    let mut rig = new_song_at(0);
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    let before = doc(&rig);
    let offer = lane(&rig, OfferPlace::Scale).remove(0);
    let OfferWrites::Key { key, .. } = offer.writes else { panic!() };
    rig.act(take(&offer));
    assert_eq!(doc(&rig).key, key);
    assert_eq!(doc(&rig).patterns, before.patterns);
}

#[test]
fn a_stale_offer_is_refused() {
    let mut rig = new_song_at(0);
    let offer = lane(&rig, OfferPlace::Chords).remove(0);
    rig.act(Action::MoreOffers { place: OfferPlace::Chords });
    assert_eq!(rig.rejection(take(&offer)), Some(lp_editor::protocol::Reason::UnknownOffer));
}

#[test]
fn an_agent_asks_auditions_and_takes_an_offer_in_one_turn() {
    let mut rig = new_song_at(0);
    let before = doc(&rig);
    let turn = TurnId(1);
    let by = |action| Action::ByAgent { turn, action: Box::new(action) };
    rig.act(by(Action::MoreOffers { place: OfferPlace::Chords }));
    let offer = lane(&rig, OfferPlace::Chords).remove(0);
    assert_eq!(rig.rejection(by(Action::Audition { action: Box::new(take(&offer)) })), None);
    assert_eq!(rig.rejection(by(take(&offer))), None);
    assert_ne!(doc(&rig), before);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

fn with_loop(template: &str) -> Rig {
    let mut rig = new_song_at(0);
    let action =
        Action::ApplyPatternTemplate { template: TemplateId(template.to_owned()), track: KIT };
    assert_eq!(rig.rejection(action), None);
    rig
}

fn every_drum_idea(rig: &mut Rig) -> Vec<OfferView> {
    let place = OfferPlace::Drums { track: KIT };
    let mut all: Vec<OfferView> = Vec::new();
    for _ in 0..6 {
        all.extend(lane(rig, place));
        rig.act(Action::MoreOffers { place });
    }
    all
}

#[test]
fn a_draw_of_breaks_and_fills_never_shows_two_ideas_of_one_kind() {
    for template in ["house/bare-bones", "hip-hop/head-nod", "techno/floor"] {
        for seed in 0..12 {
            let mut rig = new_song_at(seed * 7_919);
            let action = Action::ApplyPatternTemplate {
                template: TemplateId(template.to_owned()),
                track: KIT,
            };
            assert_eq!(rig.rejection(action), None, "{template}");
            let place = OfferPlace::Drums { track: KIT };
            for press in 0..8 {
                let titles: Vec<String> =
                    lane(&rig, place).into_iter().map(|offer| offer.technique).collect();
                let distinct: BTreeSet<&String> = titles.iter().collect();
                assert_eq!(
                    distinct.len(),
                    titles.len(),
                    "{template}, seed {seed}, press {press}: {titles:?}"
                );
                rig.act(Action::MoreOffers { place });
            }
        }
    }
}

#[test]
fn breaks_and_fills_come_from_the_beat_the_person_has() {
    let mut rig = with_loop("house/bare-bones");
    let before = doc(&rig);
    let kit = before
        .clip(before.patterns[A.index()].clips[KIT.index()].expect("a beat"))
        .expect("a beat")
        .clone();
    let ideas = every_drum_idea(&mut rig);
    assert_eq!(doc(&rig), before, "nothing is written until taken");
    let names: BTreeSet<&str> = ideas.iter().map(|offer| offer.technique.as_str()).collect();
    assert!(names.len() >= 4, "{names:?}");
    let steps = before.patterns[A.index()].chord_steps();
    let last_beat = u16::try_from(steps - 4).unwrap();
    for offer in &ideas {
        let OfferWrites::Hits { hits, .. } = &offer.writes else { panic!() };
        assert!(!offer.reason.contains('{'), "{}", offer.reason);
        for hit in hits {
            let row = &kit.lanes[hit.row.index()];
            match hit.change {
                lp_editor::protocol::HitChange::Removed => assert!(row.contains_key(&hit.step)),
                _ => assert!(!row.contains_key(&hit.step), "an offer never writes over a hit"),
            }
            if hit.change == lp_editor::protocol::HitChange::AddedForFills {
                assert!(
                    hit.step >= u16::try_from(steps).unwrap() - 16,
                    "a fill sits in the last bar"
                );
            }
        }
        if offer.technique == "Ghost notes" {
            for hit in hits {
                assert!(hit.velocity < 50 && hit.step % 4 != 0, "{hit:?}");
            }
        }
        if offer.technique == "Dropped kick" {
            assert!(hits.iter().all(|hit| hit.change == lp_editor::protocol::HitChange::Removed));
            assert_ne!(hits.len(), 0);
        }
        if offer.technique == "Snare fill" || offer.technique == "Hat roll" {
            assert!(hits.iter().any(|hit| hit.step >= last_beat));
        }
    }
}

#[test]
fn a_fill_is_taken_as_one_undo_and_plays_only_when_the_fill_is_on() {
    let mut rig = with_loop("house/bare-bones");
    let before = doc(&rig);
    let fill = every_drum_idea(&mut rig)
        .into_iter()
        .find(|offer| offer.technique == "Snare fill")
        .expect("a fill");
    let OfferWrites::Hits { hits, .. } = &fill.writes else { panic!() };
    let place = OfferPlace::Drums { track: KIT };
    let offer = loop {
        if let Some(found) = lane(&rig, place).into_iter().find(|offer| offer.writes == fill.writes)
        {
            break found;
        }
        rig.act(Action::MoreOffers { place });
    };
    assert_eq!(rig.rejection(take(&offer)), None);
    let after = doc(&rig);
    let clip = after.clip(after.patterns[A.index()].clips[KIT.index()].unwrap()).unwrap();
    for hit in hits {
        let step = &clip.lanes[hit.row.index()][&hit.step];
        assert_eq!(step.condition, Condition::Fill);
    }
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn a_loop_shorter_than_the_pattern_still_gets_breaks_and_fills_at_the_end_of_its_own_lap() {
    let mut rig = with_loop("house/bare-bones");
    let progression = lane(&rig, OfferPlace::Chords)
        .into_iter()
        .find(|offer| matches!(&offer.writes, OfferWrites::Chords { bars, .. } if *bars > 1))
        .expect("a progression that lengthens the pattern");
    assert_eq!(rig.rejection(take(&progression)), None);
    let ideas = every_drum_idea(&mut rig);
    assert_ne!(ideas.len(), 0);
    let after = doc(&rig);
    let clip = after.clip(after.patterns[A.index()].clips[KIT.index()].unwrap()).unwrap();
    let lap = clip.steps_in(&after.patterns[A.index()]);
    assert!(lap < after.patterns[A.index()].chord_steps());
    for offer in ideas {
        let OfferWrites::Hits { hits, .. } = &offer.writes else { panic!() };
        assert!(hits.iter().all(|hit| u32::from(hit.step) < lap), "{offer:?}");
    }
}

#[test]
fn breaks_and_fills_follow_loops_in_other_meters_and_grids() {
    for (template, unit) in [
        ("afrobeat/lagos", "sixteenth"),
        ("samba/batucada", "sixteenth"),
        ("trap/triplet-feel", "sixteenth-note triplet"),
        ("reggae/one-drop", "sixteenth-note triplet"),
    ] {
        let mut rig = with_loop(template);
        let before = doc(&rig);
        let pattern = &before.patterns[A.index()];
        let kit = before.clip(pattern.clips[KIT.index()].expect("a beat")).expect("a beat").clone();
        let ticks = u32::from(kit.step.ticks());
        let bar = pattern.meter.bar_ticks();
        let lap = kit.steps_in(pattern) * ticks;
        let mut beats = Vec::new();
        let mut at = 0;
        for group in &pattern.meter.grouping {
            beats.push(at);
            at += u32::from(*group) * pattern.meter.beat_ticks();
        }
        let ideas = every_drum_idea(&mut rig);
        assert_eq!(doc(&rig), before, "{template}: nothing is written until taken");
        let names: BTreeSet<&str> = ideas.iter().map(|offer| offer.technique.as_str()).collect();
        assert!(names.len() >= 3, "{template}: {names:?}");
        let rolls = ideas
            .iter()
            .filter(|offer| offer.technique == "Hat roll" || offer.technique == "Snare fill");
        assert!(rolls.clone().count() > 0, "{template}: {names:?}");
        assert!(rolls.clone().all(|offer| offer.reason.contains(unit)), "{template}");
        for offer in &ideas {
            assert!(!offer.reason.contains('{'), "{}", offer.reason);
            let OfferWrites::Hits { hits, .. } = &offer.writes else { panic!() };
            for hit in hits {
                let tick = u32::from(hit.step) * ticks;
                if hit.change == HitChange::AddedForFills {
                    assert!(tick >= lap - bar, "{template}: a fill sits in the last bar");
                }
                if offer.technique == "Ghost notes" {
                    assert!(hit.velocity < 50 && !beats.contains(&(tick % bar)), "{template}");
                }
            }
        }
        let fill = ideas
            .iter()
            .find(|offer| offer.technique == "Snare fill" || offer.technique == "Hat roll");
        let wanted = fill.expect("a fill").writes.clone();
        let place = OfferPlace::Drums { track: KIT };
        let offer = loop {
            if let Some(found) = lane(&rig, place).into_iter().find(|offer| offer.writes == wanted)
            {
                break found;
            }
            rig.act(Action::MoreOffers { place });
        };
        assert_eq!(rig.rejection(take(&offer)), None, "{template}");
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), before, "{template}");
    }
}
