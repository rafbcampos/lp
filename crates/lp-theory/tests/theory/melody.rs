use crate::common::{BAR, c_major, spans, toggled};
use lp_theory::melody::{self, LineNote, NoteRole};
use lp_theory::span::ChordSpan;
use lp_theory::text::TextKey;

fn line(notes: &[(u32, u8, u32)]) -> Vec<LineNote> {
    notes.iter().map(|&(tick, pitch, gate)| LineNote { tick, pitch, gate }).collect()
}

fn roles(progression: &str, notes: &[(u32, u8, u32)]) -> Vec<Option<NoteRole>> {
    melody::roles(c_major(), &line(notes), &spans(progression))
        .into_iter()
        .map(|n| n.map(|n| n.role))
        .collect()
}

#[test]
fn notes_are_named_by_how_they_are_reached_and_left() {
    use NoteRole::{ChordTone, Colour, Leap, Neighbour, Outside, Passing, Resolution};
    let table: &[(&[u8], &[NoteRole])] = &[
        (&[60, 62, 64], &[ChordTone, Passing, Resolution]),
        (&[64, 65, 64], &[ChordTone, Neighbour, Resolution]),
        (&[60, 65, 64], &[ChordTone, Leap, Resolution]),
        (&[60, 62, 67], &[ChordTone, Colour, ChordTone]),
        (&[60, 65, 60], &[ChordTone, Leap, ChordTone]),
        (&[60, 68, 60], &[ChordTone, Outside, ChordTone]),
        (&[64, 63, 64], &[ChordTone, Neighbour, Resolution]),
        (&[60, 62, 62, 64], &[ChordTone, Passing, Passing, Resolution]),
        (&[64, 65, 62, 64], &[ChordTone, Neighbour, Neighbour, Resolution]),
        (&[64, 65, 63, 64], &[ChordTone, Neighbour, Neighbour, Resolution]),
        (&[64, 65, 63, 67], &[ChordTone, Colour, Outside, ChordTone]),
    ];
    for (pitches, expected) in table {
        let notes: Vec<(u32, u8, u32)> =
            (0_u32..).zip(*pitches).map(|(i, p)| (i * 480, *p, 400)).collect();
        let expected: Vec<_> = expected.iter().copied().map(Some).collect();
        assert_eq!(roles("C", &notes), expected, "{pitches:?}");
    }
}

#[test]
fn a_held_note_belongs_to_the_chord_it_starts_over() {
    let held = roles("C F", &[(0, 67, BAR + 960)]);
    assert_eq!(held, [Some(NoteRole::ChordTone)]);
}

#[test]
fn an_anticipation_belongs_to_the_chord_it_rings_into() {
    let chord_of = |tick, gate| {
        melody::roles(c_major(), &line(&[(tick, 65, gate)]), &spans("C F"))[0]
            .as_ref()
            .map(|n| n.span)
    };
    assert_eq!(chord_of(BAR - 480, 960), Some(1));
    assert_eq!(chord_of(BAR - 240, 960), Some(1));
    assert_eq!(chord_of(BAR - 480, 500), Some(0));
    assert_eq!(chord_of(BAR - 960, 1920), Some(0));
    assert_eq!(chord_of(2 * BAR - 240, 960), Some(0), "the loop comes round to C");
}

#[test]
fn notes_without_a_chord_have_no_role() {
    let notes = line(&[(0, 60, 240)]);
    assert!(melody::roles(c_major(), &notes, &[])[0].is_none());
}

fn texts(progression: &str, notes: &[(u32, u8, u32)]) -> Vec<TextKey> {
    melody::roles(c_major(), &line(notes), &spans(progression))
        .into_iter()
        .flatten()
        .map(|n| n.reason.key)
        .collect()
}

#[test]
fn a_held_note_that_the_new_chord_disowns_is_resolved_by_step() {
    let held = [(1920, 69, 960), (2880, 65, 2880), (BAR + 1920, 64, 960)];
    assert_eq!(texts("F C", &held)[2], TextKey::RoleResolution);
    let kept = [(1920, 69, 960), (2880, 65, 900), (BAR + 1920, 64, 960)];
    assert_eq!(texts("F C", &kept)[2], TextKey::RoleChordTone);
    let legato = [(1920, 69, 960), (2880, 65, 960), (BAR, 64, 960)];
    assert_eq!(texts("F C", &legato)[2], TextKey::RoleChordTone);
}

#[test]
fn repeated_notes_across_a_change_are_suspensions_anticipations_or_pedals() {
    let restruck = [(2880, 65, 480), (BAR, 65, 960), (BAR + 1920, 64, 960)];
    assert_eq!(
        texts("F C", &restruck),
        [TextKey::RoleChordTone, TextKey::RoleSuspension, TextKey::RoleResolution]
    );
    let early = [(0, 65, 480), (BAR - 480, 64, 240), (BAR, 64, 960)];
    assert_eq!(
        texts("F C", &early),
        [TextKey::RoleChordTone, TextKey::RoleAnticipation, TextKey::RoleChordTone]
    );
    let pedal = [(0, 60, 480), (BAR, 60, 960), (BAR + 1920, 67, 960)];
    assert_eq!(texts("C G", &pedal)[1], TextKey::RolePedal);
}

#[test]
fn a_leap_that_steps_into_the_chord_is_an_appoggiatura() {
    let leaning = [(0, 60, 240), (960, 69, 240), (1920, 67, 960)];
    assert_eq!(texts("C", &leaning)[1], TextKey::RoleAppoggiatura);
    let stranded = [(0, 60, 240), (960, 69, 240), (1920, 64, 960)];
    assert_eq!(texts("C", &stranded)[1], TextKey::RoleLeap);
}

#[test]
fn a_note_is_judged_against_the_tones_a_shaped_chord_really_has() {
    let over = |chord| {
        let spans = [ChordSpan { chord, start_tick: 0, end_tick: BAR }];
        let notes = line(&[(0, 60, 400), (480, 62, 400), (960, 67, 400)]);
        let roles = melody::roles(c_major(), &notes, &spans);
        roles.into_iter().map(|note| note.map(|note| note.role)).collect::<Vec<_>>()
    };
    let tone = Some(NoteRole::ChordTone);
    assert_eq!(over(toggled("C", "D")), [tone, tone, tone]);
    assert_eq!(over(toggled("C", "D G")), [tone, tone, Some(NoteRole::Leap)]);
}
