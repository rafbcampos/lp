use std::collections::BTreeMap;
use std::sync::Arc;

use crate::host::HostRequest;

pub(crate) const TEMP_SUFFIX: &str = ".tmp";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Idle,
    Writing(Arc<Vec<u8>>),
    Replacing(Arc<Vec<u8>>),
}

#[derive(Debug, Clone)]
struct File {
    phase: Phase,
    wanted: Option<Arc<Vec<u8>>>,
    doomed: bool,
    failed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Progress {
    Fine,
    FirstFailure,
}

#[derive(Debug, Default)]
pub(crate) struct Storage {
    files: BTreeMap<String, File>,
}

fn temp_key(key: &str) -> String {
    format!("{key}{TEMP_SUFFIX}")
}

impl Storage {
    pub(crate) fn put(&mut self, key: &str, bytes: Vec<u8>, out: &mut Vec<HostRequest>) {
        let file = self.files.entry(key.to_owned()).or_insert(File {
            phase: Phase::Idle,
            wanted: None,
            doomed: false,
            failed: false,
        });
        let bytes = Arc::new(bytes);
        out.push(HostRequest::Journal { key: key.to_owned(), bytes: Arc::clone(&bytes) });
        file.wanted = Some(bytes);
        file.doomed = false;
        start(key, file, out);
    }

    pub(crate) fn delete(&mut self, key: &str, out: &mut Vec<HostRequest>) {
        out.push(HostRequest::Forget { key: key.to_owned() });
        match self.files.get_mut(key) {
            Some(file) if file.phase != Phase::Idle => {
                file.wanted = None;
                file.doomed = true;
            }
            _ => {
                self.files.remove(key);
                out.push(HostRequest::Delete { key: key.to_owned() });
            }
        }
    }

    pub(crate) fn retry_failed(&mut self, out: &mut Vec<HostRequest>) {
        for (key, file) in &mut self.files {
            start(key, file, out);
        }
    }

    pub(crate) fn written(&mut self, temp: &str, ok: bool, out: &mut Vec<HostRequest>) -> Progress {
        let Some(key) = temp.strip_suffix(TEMP_SUFFIX) else { return Progress::Fine };
        let Some(file) = self.files.get_mut(key) else { return Progress::Fine };
        let Phase::Writing(bytes) = &file.phase else { return Progress::Fine };
        let bytes = Arc::clone(bytes);
        if !ok {
            return self.fail(key, bytes, out);
        }
        if file.doomed {
            self.files.remove(key);
            out.push(HostRequest::Delete { key: temp.to_owned() });
            out.push(HostRequest::Delete { key: key.to_owned() });
            return Progress::Fine;
        }
        file.phase = Phase::Replacing(bytes);
        out.push(HostRequest::Replace { from: temp.to_owned(), to: key.to_owned() });
        Progress::Fine
    }

    pub(crate) fn replaced(&mut self, key: &str, ok: bool, out: &mut Vec<HostRequest>) -> Progress {
        let Some(file) = self.files.get_mut(key) else { return Progress::Fine };
        let Phase::Replacing(bytes) = &file.phase else { return Progress::Fine };
        let bytes = Arc::clone(bytes);
        if !ok {
            return self.fail(key, bytes, out);
        }
        file.phase = Phase::Idle;
        file.failed = false;
        if file.doomed {
            self.files.remove(key);
            out.push(HostRequest::Delete { key: key.to_owned() });
        } else if file.wanted.is_some() {
            start(key, file, out);
        } else {
            out.push(HostRequest::Forget { key: key.to_owned() });
        }
        Progress::Fine
    }

    fn fail(&mut self, key: &str, bytes: Arc<Vec<u8>>, out: &mut Vec<HostRequest>) -> Progress {
        let Some(file) = self.files.get_mut(key) else { return Progress::Fine };
        file.phase = Phase::Idle;
        if file.doomed {
            self.files.remove(key);
            out.push(HostRequest::Delete { key: temp_key(key) });
            out.push(HostRequest::Delete { key: key.to_owned() });
            return Progress::Fine;
        }
        file.wanted.get_or_insert(bytes);
        if std::mem::replace(&mut file.failed, true) {
            Progress::Fine
        } else {
            Progress::FirstFailure
        }
    }
}

fn start(key: &str, file: &mut File, out: &mut Vec<HostRequest>) {
    if file.phase != Phase::Idle {
        return;
    }
    if let Some(bytes) = file.wanted.take() {
        out.push(HostRequest::Write { key: temp_key(key), bytes: Arc::clone(&bytes) });
        file.phase = Phase::Writing(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "song-1.json";
    const TEMP: &str = "song-1.json.tmp";

    fn write(bytes: &[u8]) -> HostRequest {
        HostRequest::Write { key: TEMP.to_owned(), bytes: Arc::new(bytes.to_vec()) }
    }

    fn replace() -> HostRequest {
        HostRequest::Replace { from: TEMP.to_owned(), to: KEY.to_owned() }
    }

    fn journal(bytes: &[u8]) -> HostRequest {
        HostRequest::Journal { key: KEY.to_owned(), bytes: Arc::new(bytes.to_vec()) }
    }

    fn forget() -> HostRequest {
        HostRequest::Forget { key: KEY.to_owned() }
    }

    fn delete(key: &str) -> HostRequest {
        HostRequest::Delete { key: key.to_owned() }
    }

    fn run(step: impl FnOnce(&mut Vec<HostRequest>)) -> Vec<HostRequest> {
        let mut out = Vec::new();
        step(&mut out);
        out
    }

    #[test]
    fn the_real_key_is_replaced_only_after_the_whole_write_is_confirmed() {
        let mut storage = Storage::default();
        assert_eq!(run(|out| storage.put(KEY, b"a".to_vec(), out)), [journal(b"a"), write(b"a")]);
        assert_eq!(
            run(|out| assert_eq!(storage.written(TEMP, true, out), Progress::Fine)),
            [replace()]
        );
        assert_eq!(
            run(|out| assert_eq!(storage.replaced(KEY, true, out), Progress::Fine)),
            [forget()],
            "the journal is needed until the real key holds the change"
        );
    }

    #[test]
    fn a_newer_version_is_journaled_at_once_and_waits_for_the_write_in_progress() {
        let mut storage = Storage::default();
        run(|out| storage.put(KEY, b"a".to_vec(), out));
        assert_eq!(run(|out| storage.put(KEY, b"b".to_vec(), out)), [journal(b"b")]);
        assert_eq!(run(|out| storage.put(KEY, b"c".to_vec(), out)), [journal(b"c")]);
        run(|out| {
            storage.written(TEMP, true, out);
        });
        assert_eq!(
            run(|out| {
                storage.replaced(KEY, true, out);
            }),
            [write(b"c")],
            "the journal still holds what the real key does not"
        );
    }

    #[test]
    fn a_failed_write_is_reported_once_and_tried_again() {
        let mut storage = Storage::default();
        run(|out| storage.put(KEY, b"a".to_vec(), out));
        let mut out = Vec::new();
        assert_eq!(storage.written(TEMP, false, &mut out), Progress::FirstFailure);
        assert_eq!(out, [], "the real key must not be replaced");
        assert_eq!(run(|out| storage.retry_failed(out)), [write(b"a")]);
        assert_eq!(storage.written(TEMP, true, &mut out), Progress::Fine);
        assert_eq!(storage.replaced(KEY, false, &mut out), Progress::Fine);
        assert_eq!(run(|out| storage.retry_failed(out)), [write(b"a")]);
    }

    #[test]
    fn a_failed_old_version_never_overwrites_a_newer_one() {
        let mut storage = Storage::default();
        run(|out| storage.put(KEY, b"old".to_vec(), out));
        run(|out| storage.put(KEY, b"new".to_vec(), out));
        run(|out| {
            storage.written(TEMP, false, out);
        });
        assert_eq!(run(|out| storage.retry_failed(out)), [write(b"new")]);
    }

    #[test]
    fn deleting_during_a_write_leaves_nothing_behind() {
        let mut storage = Storage::default();
        run(|out| storage.put(KEY, b"a".to_vec(), out));
        assert_eq!(run(|out| storage.delete(KEY, out)), [forget()]);
        assert_eq!(
            run(|out| {
                storage.written(TEMP, true, out);
            }),
            [delete(TEMP), delete(KEY)]
        );
        assert_eq!(run(|out| storage.delete(KEY, out)), [forget(), delete(KEY)]);
    }
}
