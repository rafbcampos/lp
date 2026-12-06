use std::fmt;

use serde::Serialize;
use serde_json::Value;

use crate::{ModelError, Project, validate};

pub const SCHEMA_VERSION: u32 = 9;

type Migration = fn(Value) -> Result<Value, LoadError>;

const MIGRATIONS_FROM_VERSION_1: &[Migration] = &[
    effects_listen_to_their_own_input,
    instruments_have_open_sockets,
    the_shell_filter_gains_a_fourth_type,
    instruments_may_play_a_sample_and_no_older_sample_had_audio,
    a_removed_sample_leaves_its_place_empty,
    melodic_tracks_name_the_line_they_play,
    samplers_remember_their_cut_and_reversed_slices_and_samples_their_zero_crossings,
    chords_name_the_tones_added_to_them_and_left_out,
];

const SHELL_FILTER_TYPE: &str = "0";
const SHELL_FILTER_TYPE_ID: u64 = 0;
const FILTER_TYPE_SPAN_BEFORE: f64 = 2.0;
const FILTER_TYPE_SPAN_AFTER: f64 = 3.0;

fn effects_listen_to_their_own_input(mut project: Value) -> Result<Value, LoadError> {
    let mut chains = vec!["/master/inserts".to_owned()];
    for list in ["tracks", "buses"] {
        let owners = project.get(list).and_then(Value::as_array);
        let count = owners.ok_or_else(|| LoadError::Malformed(format!("no {list}")))?.len();
        chains.extend((0..count).map(|index| format!("/{list}/{index}/inserts")));
    }
    for chain in chains {
        let inserts = project.pointer_mut(&chain).and_then(Value::as_array_mut);
        for fx in inserts.into_iter().flatten().filter_map(Value::as_object_mut) {
            fx.insert("sidechain".to_owned(), Value::Null);
        }
    }
    Ok(project)
}

fn instruments_have_open_sockets(mut project: Value) -> Result<Value, LoadError> {
    let instruments = project.get_mut("instruments").and_then(Value::as_array_mut);
    let instruments =
        instruments.ok_or_else(|| LoadError::Malformed("no instruments".to_owned()))?;
    for instrument in instruments.iter_mut().filter_map(Value::as_object_mut) {
        let open = vec![Value::Null; crate::limits::MOD_SLOTS];
        instrument.insert("slots".to_owned(), Value::Array(open));
    }
    Ok(project)
}

fn the_shell_filter_gains_a_fourth_type(mut project: Value) -> Result<Value, LoadError> {
    let rescale = |value: &mut Value| {
        if let Some(stored) = value.as_f64() {
            *value = Value::from(stored * FILTER_TYPE_SPAN_BEFORE / FILTER_TYPE_SPAN_AFTER);
        }
    };
    let instruments = project.get_mut("instruments").and_then(Value::as_array_mut);
    let instruments =
        instruments.ok_or_else(|| LoadError::Malformed("no instruments".to_owned()))?;
    for instrument in instruments.iter_mut() {
        if let Some(filter) = instrument.pointer_mut(&format!("/shell/{SHELL_FILTER_TYPE}")) {
            rescale(filter);
        }
    }
    let clips = project.get_mut("clips").and_then(Value::as_array_mut);
    let lanes = clips.into_iter().flatten().filter_map(|clip| clip.get_mut("lanes"));
    let steps = lanes
        .filter_map(Value::as_array_mut)
        .flatten()
        .filter_map(Value::as_object_mut)
        .flat_map(|lane| lane.values_mut());
    let locks = steps.filter_map(|step| step.get_mut("locks")).filter_map(Value::as_array_mut);
    for lock in locks.flatten() {
        let on_shell = lock.pointer("/target/type").and_then(Value::as_str) == Some("shell");
        let on_filter_type =
            lock.get("param").and_then(Value::as_u64) == Some(SHELL_FILTER_TYPE_ID);
        if let (true, true, Some(value)) = (on_shell, on_filter_type, lock.get_mut("value")) {
            rescale(value);
        }
    }
    Ok(project)
}

fn instruments_may_play_a_sample_and_no_older_sample_had_audio(
    mut project: Value,
) -> Result<Value, LoadError> {
    let instruments = project.get_mut("instruments").and_then(Value::as_array_mut);
    let instruments =
        instruments.ok_or_else(|| LoadError::Malformed("no instruments".to_owned()))?;
    for instrument in instruments.iter_mut().filter_map(Value::as_object_mut) {
        instrument.insert("sample".to_owned(), Value::Null);
    }
    if let Some(samples) = project.get_mut("samples").and_then(Value::as_array_mut) {
        samples.clear();
    }
    Ok(project)
}

fn a_removed_sample_leaves_its_place_empty(project: Value) -> Result<Value, LoadError> {
    match project.get("samples") {
        Some(Value::Array(_)) => Ok(project),
        _ => Err(LoadError::Malformed("no list of samples".to_owned())),
    }
}

fn melodic_tracks_name_the_line_they_play(mut project: Value) -> Result<Value, LoadError> {
    let tracks = project.get_mut("tracks").and_then(Value::as_array_mut);
    let tracks = tracks.ok_or_else(|| LoadError::Malformed("no tracks".to_owned()))?;
    let kinds = tracks.iter_mut().filter_map(|track| track.get_mut("kind"));
    for kind in kinds.filter_map(Value::as_object_mut) {
        if kind.get("type").and_then(Value::as_str) == Some("melodic") {
            kind.insert("line".to_owned(), Value::Null);
        }
    }
    Ok(project)
}

fn samplers_remember_their_cut_and_reversed_slices_and_samples_their_zero_crossings(
    mut project: Value,
) -> Result<Value, LoadError> {
    let samples = project.get_mut("samples").and_then(Value::as_array_mut);
    for sample in samples.into_iter().flatten().filter_map(Value::as_object_mut) {
        sample.insert("crossings".to_owned(), Value::Array(Vec::new()));
    }
    let instruments = project.get_mut("instruments").and_then(Value::as_array_mut);
    let instruments =
        instruments.ok_or_else(|| LoadError::Malformed("no instruments".to_owned()))?;
    let uses = instruments
        .iter_mut()
        .filter_map(|instrument| instrument.get_mut("sample"))
        .filter_map(Value::as_object_mut);
    for used in uses {
        used.insert("cut".to_owned(), Value::Null);
        used.insert("reversed".to_owned(), Value::Array(Vec::new()));
    }
    Ok(project)
}

fn chords_name_the_tones_added_to_them_and_left_out(
    mut project: Value,
) -> Result<Value, LoadError> {
    let patterns = project.get_mut("patterns").and_then(Value::as_array_mut);
    let patterns = patterns.ok_or_else(|| LoadError::Malformed("no patterns".to_owned()))?;
    let lanes = patterns.iter_mut().filter_map(|pattern| pattern.get_mut("chords"));
    for chord in lanes.filter_map(Value::as_array_mut).flatten().filter_map(Value::as_object_mut) {
        chord.insert("added".to_owned(), Value::from(0));
        chord.insert("omitted".to_owned(), Value::from(0));
    }
    Ok(project)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Malformed(String),
    NewerSchema { found: u64 },
    Invalid(ModelError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(reason) => write!(f, "not a project: {reason}"),
            Self::NewerSchema { found } => write!(f, "schema version {found} is too new"),
            Self::Invalid(error) => write!(f, "invalid project: {error}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<serde_json::Error> for LoadError {
    fn from(error: serde_json::Error) -> Self {
        Self::Malformed(error.to_string())
    }
}

#[derive(Serialize)]
struct File<'a> {
    schema_version: u32,
    project: &'a Project,
}

pub fn to_json(project: &Project) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = serde_json::to_vec(&File { schema_version: SCHEMA_VERSION, project })?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn from_json(bytes: &[u8]) -> Result<Project, LoadError> {
    let file: Value = serde_json::from_slice(bytes)?;
    let Value::Object(mut file) = file else {
        return Err(LoadError::Malformed("not an object".to_owned()));
    };
    let version = file
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| LoadError::Malformed("no schema version".to_owned()))?;
    let project =
        file.remove("project").ok_or_else(|| LoadError::Malformed("no project".to_owned()))?;
    let project: Project =
        serde_json::from_value(migrate(project, version, MIGRATIONS_FROM_VERSION_1)?)?;
    validate(&project).map_err(LoadError::Invalid)?;
    Ok(project)
}

fn migrate(project: Value, version: u64, migrations: &[Migration]) -> Result<Value, LoadError> {
    let first = version
        .checked_sub(1)
        .ok_or_else(|| LoadError::Malformed("schema version 0".to_owned()))?;
    let steps = usize::try_from(first)
        .ok()
        .and_then(|first| migrations.get(first..))
        .ok_or(LoadError::NewerSchema { found: version })?;
    steps.iter().try_fold(project, |project, step| step(project))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const fn steps() -> &'static [Migration] {
        &[|value| Ok(json!([value, "one to two"])), |value| Ok(json!([value, "two to three"]))]
    }

    #[test]
    fn migrations_run_in_order_from_the_stored_version() {
        assert_eq!(
            migrate(json!("p"), 1, steps()),
            Ok(json!([["p", "one to two"], "two to three"]))
        );
        assert_eq!(migrate(json!("p"), 2, steps()), Ok(json!(["p", "two to three"])));
        assert_eq!(migrate(json!("p"), 3, steps()), Ok(json!("p")));
    }

    #[test]
    fn a_newer_schema_is_refused() {
        assert_eq!(migrate(json!("p"), 4, steps()), Err(LoadError::NewerSchema { found: 4 }));
        assert!(matches!(migrate(json!("p"), 0, steps()), Err(LoadError::Malformed(_))));
    }

    #[test]
    fn there_is_one_migration_per_version_step() {
        assert_eq!(
            MIGRATIONS_FROM_VERSION_1.len() + 1,
            usize::try_from(SCHEMA_VERSION).unwrap_or(0)
        );
    }

    #[test]
    fn bytes_that_are_not_a_project_are_refused() {
        for bytes in [&b""[..], b"{", b"[]", b"{}", b"{\"schema_version\":1}", b"\xFF\xFE"] {
            assert!(matches!(from_json(bytes), Err(LoadError::Malformed(_))), "{bytes:?}");
        }
        let next = u64::from(SCHEMA_VERSION) + 1;
        let newer = format!(r#"{{"schema_version":{next},"project":{{}}}}"#);
        assert_eq!(from_json(newer.as_bytes()), Err(LoadError::NewerSchema { found: next }));
    }
}
