use lp_model::Tones;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Third {
    Major,
    Minor,
    Fourth,
    Second,
    Absent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fifth {
    Perfect,
    Flat,
    Sharp,
    Absent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Seventh {
    Dominant,
    Major,
    Diminished,
    Absent,
}

struct Unread(Tones);

impl Unread {
    fn take(&mut self, semitones: u8) -> bool {
        let held = self.0.contains(semitones);
        self.0 = self.0.without(semitones);
        held
    }

    fn holds(&self, semitones: u8) -> bool {
        self.0.contains(semitones)
    }
}

fn third_of(unread: &mut Unread) -> Third {
    if unread.take(4) {
        Third::Major
    } else if unread.take(3) {
        Third::Minor
    } else {
        Third::Absent
    }
}

fn fifth_of(unread: &mut Unread) -> Fifth {
    if unread.take(7) {
        Fifth::Perfect
    } else if unread.take(6) {
        Fifth::Flat
    } else if unread.take(8) {
        Fifth::Sharp
    } else {
        Fifth::Absent
    }
}

fn seventh_of(unread: &mut Unread, diminished: bool) -> Seventh {
    if unread.take(10) {
        Seventh::Dominant
    } else if unread.take(11) {
        Seventh::Major
    } else if diminished && unread.take(9) {
        Seventh::Diminished
    } else {
        Seventh::Absent
    }
}

fn suspended(unread: &mut Unread, third: Third) -> Third {
    match third {
        Third::Absent if unread.take(5) => Third::Fourth,
        Third::Absent if unread.take(2) => Third::Second,
        other => other,
    }
}

fn highest_stacked(unread: &mut Unread) -> u8 {
    if !unread.holds(2) {
        return 7;
    }
    unread.take(2);
    if unread.take(9) {
        unread.take(5);
        13
    } else if unread.take(5) {
        11
    } else {
        9
    }
}

fn sixth_of(unread: &mut Unread) -> &'static str {
    if !unread.take(9) {
        ""
    } else if unread.take(2) {
        "6/9"
    } else {
        "6"
    }
}

fn joined(base: &str, marks: &[String]) -> String {
    let altered = |mark: &str| mark.starts_with(['♭', '♯']);
    let plainly_added = |mark: &str| {
        mark.strip_prefix("add")
            .is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()))
    };
    match marks {
        [] => base.to_owned(),
        [only] if altered(only) && !base.is_empty() => format!("{base}{only}"),
        [only] if plainly_added(only) && base.is_empty() => only.clone(),
        marks => format!("{base}({})", marks.join(",")),
    }
}

pub(crate) fn of(tones: Tones) -> String {
    let tones = tones.without(0);
    if tones == Tones::of([7]) {
        return "5".to_owned();
    }
    let mut unread = Unread(tones);
    let third = third_of(&mut unread);
    let fifth = fifth_of(&mut unread);
    let diminished = third == Third::Minor && fifth == Fifth::Flat;
    let seventh = seventh_of(&mut unread, diminished);
    let third = suspended(&mut unread, third);
    let stacks = matches!(seventh, Seventh::Dominant | Seventh::Major);
    let augmented = third == Third::Major && fifth == Fifth::Sharp && seventh == Seventh::Absent;
    let fully_diminished = diminished && matches!(seventh, Seventh::Absent | Seventh::Diminished);
    let has_a_third = matches!(third, Third::Major | Third::Minor);
    let top = if stacks { highest_stacked(&mut unread) } else { 7 };
    let sixth = if seventh == Seventh::Absent && has_a_third && !augmented && !fully_diminished {
        sixth_of(&mut unread)
    } else {
        ""
    };
    let minor = if third == Third::Minor { "m" } else { "" };
    let body = match seventh {
        _ if augmented => "aug".to_owned(),
        Seventh::Diminished => "dim7".to_owned(),
        Seventh::Absent if fully_diminished => "dim".to_owned(),
        Seventh::Absent => format!("{minor}{sixth}"),
        Seventh::Dominant if diminished => format!("m{top}♭5"),
        Seventh::Dominant => format!("{minor}{top}"),
        Seventh::Major if third == Third::Minor => format!("m(maj{top})"),
        Seventh::Major => format!("maj{top}"),
    };
    let suspension = match third {
        Third::Fourth => "sus4",
        Third::Second => "sus2",
        Third::Major | Third::Minor | Third::Absent => "",
    };
    let extends = seventh != Seventh::Absent || !sixth.is_empty();
    let add = if extends { "" } else { "add" };
    let own_fifth = augmented || (diminished && seventh != Seventh::Major);
    let marks = [
        (fifth == Fifth::Flat && !own_fifth).then(|| "♭5".to_owned()),
        (fifth == Fifth::Sharp && !own_fifth).then(|| "♯5".to_owned()),
        unread.take(1).then(|| format!("{add}♭9")),
        unread.take(3).then(|| format!("{add}♯9")),
        unread.take(6).then(|| format!("{add}♯11")),
        unread.take(8).then(|| format!("{add}♭13")),
        unread.take(2).then(|| "add9".to_owned()),
        unread.take(5).then(|| if extends { "add11" } else { "add4" }.to_owned()),
        unread.take(9).then(|| if extends { "add13" } else { "add6" }.to_owned()),
        unread.take(11).then(|| "addmaj7".to_owned()),
        (third == Third::Absent).then(|| "no3".to_owned()),
        (fifth == Fifth::Absent).then(|| "no5".to_owned()),
    ];
    let marks: Vec<String> = marks.into_iter().flatten().collect();
    joined(&format!("{body}{suspension}"), &marks)
}
