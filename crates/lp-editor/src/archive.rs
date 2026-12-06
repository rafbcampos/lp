use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::weight;

const PROJECT_FILE: &str = "project.json";
const SAMPLE_FOLDER: &str = "samples/";
const SAMPLE_EXTENSION: &str = ".wav";
const MAX_PARSED_BYTES: usize = 512 * 1024 * 1024;
const MAX_PROJECT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SAMPLE_FILE_BYTES: u64 = 60 * 48_000 * 2 * 4 + 1_024;
const MAX_SAMPLE_BYTES: u64 = 96 * 1024 * 1024 + 128 * 1_024;
const HASH_CHARS: usize = 64;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Unpacked {
    pub(crate) project_json: Vec<u8>,
    pub(crate) samples: BTreeMap<String, Vec<u8>>,
}

pub(crate) fn pack(project_json: &[u8], samples: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(PROJECT_FILE, options).ok()?;
    zip.write_all(project_json).ok()?;
    for (hash, wav) in samples {
        zip.start_file(format!("{SAMPLE_FOLDER}{hash}{SAMPLE_EXTENSION}"), options).ok()?;
        zip.write_all(wav).ok()?;
    }
    Some(zip.finish().ok()?.into_inner())
}

fn sample_hash(name: &str) -> Option<&str> {
    let hash = name.strip_prefix(SAMPLE_FOLDER)?.strip_suffix(SAMPLE_EXTENSION)?;
    let is_hash = hash.len() == HASH_CHARS
        && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    is_hash.then_some(hash)
}

fn read_at_most(file: impl Read, most: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (u64::try_from(read).ok()? <= most).then_some(bytes)
}

pub(crate) fn unpack(bytes: &[u8]) -> Option<Unpacked> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let project_json = read_at_most(zip.by_name(PROJECT_FILE).ok()?, MAX_PROJECT_BYTES)?;
    if !weight::is_within(&project_json, MAX_PARSED_BYTES) {
        return None;
    }
    let mut samples = BTreeMap::new();
    let mut left = MAX_SAMPLE_BYTES;
    for index in 0..zip.len() {
        let file = zip.by_index(index).ok()?;
        let Ok(name) = file.name() else { continue };
        let Some(hash) = sample_hash(&name).map(str::to_owned) else { continue };
        let wav = read_at_most(file, MAX_SAMPLE_FILE_BYTES.min(left))?;
        left -= u64::try_from(wav.len()).ok()?;
        samples.insert(hash, wav);
    }
    Some(Unpacked { project_json, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> BTreeMap<String, Vec<u8>> {
        BTreeMap::new()
    }

    #[test]
    fn what_is_packed_is_unpacked() {
        let packed = pack(b"{\"a\":1}", &none()).expect("packs");
        let unpacked = unpack(&packed).expect("unpacks");
        assert_eq!(unpacked.project_json, b"{\"a\":1}");
        assert!(unpacked.samples.is_empty());
    }

    #[test]
    fn samples_travel_beside_the_project_under_their_hash() {
        let hash = "ab".repeat(32);
        let samples = BTreeMap::from([(hash.clone(), b"RIFF....".to_vec())]);
        let unpacked = unpack(&pack(b"{}", &samples).expect("packs")).expect("unpacks");
        assert_eq!(unpacked.samples, samples);
    }

    #[test]
    fn files_that_are_not_samples_of_ours_are_left_behind() {
        let options = SimpleFileOptions::default();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            (PROJECT_FILE, &b"{}"[..]),
            ("samples/not-a-hash.wav", b"x"),
            ("samples/ABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABAB.wav", b"x"),
            ("../escape.wav", b"x"),
        ] {
            zip.start_file(name, options).expect("a name");
            zip.write_all(bytes).expect("written");
        }
        let packed = zip.finish().expect("finished").into_inner();
        assert_eq!(unpack(&packed).expect("unpacks").samples, none());
    }

    #[test]
    fn a_sample_larger_than_any_sample_can_be_is_refused() {
        let hash = "cd".repeat(32);
        let oversized = vec![0_u8; usize::try_from(MAX_SAMPLE_FILE_BYTES).unwrap_or(0) + 1];
        let packed = pack(b"{}", &BTreeMap::from([(hash, oversized)])).expect("packs");
        assert_eq!(unpack(&packed), None);
    }

    #[test]
    fn a_small_file_that_would_take_gigabytes_to_read_is_refused() {
        let flood = format!("[{}]", vec!["{\"a\":0}"; 2_000_000].join(","));
        assert_eq!(unpack(&pack(flood.as_bytes(), &none()).expect("packs")), None);
    }

    #[test]
    fn bytes_that_are_not_an_archive_are_refused() {
        assert_eq!(unpack(b""), None);
        assert_eq!(unpack(b"PK not really"), None);
        let mut cut = pack(b"\"project\"", &none()).expect("packs");
        cut.truncate(cut.len() / 2);
        assert_eq!(unpack(&cut), None);
    }
}
