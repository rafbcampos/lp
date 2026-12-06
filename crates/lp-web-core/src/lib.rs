use lp_editor::agent::is_news;
use lp_editor::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use lp_editor::protocol::SampleProblem;
use lp_editor::{Editor, Entropy, Output, Paced};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(typescript_custom_section)]
const HOST_PORT: &str = r"
export interface HostPort {
  engine(records: Uint8Array): void;
  event(json: string, news: boolean): void;
  list(): void;
  read(key: string): void;
  journal(key: string, bytes: Uint8Array): void;
  forget(key: string): void;
  write(key: string, bytes: Uint8Array): void;
  replace(from: string, to: string): void;
  remove(key: string): void;
  saveFile(name: string, bytes: Uint8Array): void;
  pickFile(): void;
  pickSample(): void;
  fetchKit(kit: string, files: string[]): void;
  keepSample(key: string): void;
  estimateStorage(): void;
  uploadSample(sample: number, key: string, frames: number, channels: number): void;
  renderNext(run: number): void;
  appendFile(bytes: Uint8Array): void;
  finishFile(name: string, header: Uint8Array): void;
  discardFile(): void;
}
";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "HostPort")]
    pub type HostPort;

    #[wasm_bindgen(method)]
    fn engine(this: &HostPort, records: &[u8]);
    #[wasm_bindgen(method)]
    fn event(this: &HostPort, json: &str, news: bool);
    #[wasm_bindgen(method)]
    fn list(this: &HostPort);
    #[wasm_bindgen(method)]
    fn read(this: &HostPort, key: &str);
    #[wasm_bindgen(method)]
    fn journal(this: &HostPort, key: &str, bytes: &[u8]);
    #[wasm_bindgen(method)]
    fn forget(this: &HostPort, key: &str);
    #[wasm_bindgen(method)]
    fn write(this: &HostPort, key: &str, bytes: &[u8]);
    #[wasm_bindgen(method)]
    fn replace(this: &HostPort, from: &str, to: &str);
    #[wasm_bindgen(method)]
    fn remove(this: &HostPort, key: &str);
    #[wasm_bindgen(method, js_name = saveFile)]
    fn save_file(this: &HostPort, name: &str, bytes: Vec<u8>);
    #[wasm_bindgen(method, js_name = pickFile)]
    fn pick_file(this: &HostPort);

    #[wasm_bindgen(method, js_name = pickSample)]
    fn pick_sample(this: &HostPort);

    #[wasm_bindgen(method, js_name = fetchKit)]
    fn fetch_kit(this: &HostPort, kit: &str, files: Vec<String>);

    #[wasm_bindgen(method, js_name = keepSample)]
    fn keep_sample(this: &HostPort, key: &str);
    #[wasm_bindgen(method, js_name = estimateStorage)]
    fn estimate_storage(this: &HostPort);

    #[wasm_bindgen(method, js_name = uploadSample)]
    fn upload_sample(this: &HostPort, sample: u16, key: &str, frames: u32, channels: u8);
    #[wasm_bindgen(method, js_name = renderNext)]
    fn render_next(this: &HostPort, run: u32);
    #[wasm_bindgen(method, js_name = appendFile)]
    fn append_file(this: &HostPort, bytes: Vec<u8>);
    #[wasm_bindgen(method, js_name = finishFile)]
    fn finish_file(this: &HostPort, name: &str, header: Vec<u8>);
    #[wasm_bindgen(method, js_name = discardFile)]
    fn discard_file(this: &HostPort);
}

impl HostPort {
    fn send(&self, records: &[u8]) {
        if !records.is_empty() {
            self.engine(records);
        }
    }

    fn request(&self, request: HostRequest) {
        match request {
            HostRequest::List => self.list(),
            HostRequest::Read { key } => self.read(&key),
            HostRequest::Journal { key, bytes } => self.journal(&key, &bytes),
            HostRequest::Forget { key } => self.forget(&key),
            HostRequest::Write { key, bytes } => self.write(&key, &bytes),
            HostRequest::Replace { from, to } => self.replace(&from, &to),
            HostRequest::Delete { key } => self.remove(&key),
            HostRequest::SaveFile { name, bytes } => self.save_file(&name, bytes),
            HostRequest::PickFile => self.pick_file(),
            HostRequest::PickSample => self.pick_sample(),
            HostRequest::FetchKit { kit, files } => self.fetch_kit(&kit, files),
            HostRequest::KeepSample { key } => self.keep_sample(&key),
            HostRequest::EstimateStorage => self.estimate_storage(),
            HostRequest::UploadSample { sample, key, frames, channels } => {
                self.upload_sample(sample, &key, frames, channels);
            }
            HostRequest::RenderNext { run } => self.render_next(run),
            HostRequest::AppendFile { bytes } => self.append_file(bytes),
            HostRequest::FinishFile { name, header } => self.finish_file(&name, header),
            HostRequest::DiscardFile => self.discard_file(),
        }
    }

    fn deliver(&self, output: Output) {
        self.send(&output.engine_commands);
        for event in &output.events {
            if let Ok(json) = serde_json::to_string(event) {
                self.event(&json, is_news(event));
            }
        }
        for request in output.host_requests {
            self.request(request);
        }
    }
}

#[wasm_bindgen]
pub struct SampleAnalysis {
    meta: Option<String>,
    hash: Option<String>,
    wav: Vec<u8>,
    problem: Option<String>,
}

#[wasm_bindgen]
impl SampleAnalysis {
    #[must_use]
    pub fn meta(&self) -> Option<String> {
        self.meta.clone()
    }

    #[must_use]
    pub fn hash(&self) -> Option<String> {
        self.hash.clone()
    }

    #[must_use]
    pub fn problem(&self) -> Option<String> {
        self.problem.clone()
    }

    #[must_use]
    pub fn take_wav(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.wav)
    }
}

#[wasm_bindgen]
#[must_use]
pub fn analyse_sample(name: &str, bytes: &[u8]) -> SampleAnalysis {
    let named = |problem: SampleProblem| {
        serde_json::to_value(problem).ok().and_then(|value| value.as_str().map(str::to_owned))
    };
    match lp_editor::samples::analyse(name, bytes) {
        Ok(analysed) => match serde_json::to_string(&analysed.meta) {
            Ok(meta) => SampleAnalysis {
                meta: Some(meta),
                hash: Some(analysed.meta.hash),
                wav: analysed.wav,
                problem: None,
            },
            Err(_) => SampleAnalysis {
                meta: None,
                hash: None,
                wav: Vec::new(),
                problem: named(SampleProblem::DecoderFailed),
            },
        },
        Err(problem) => {
            SampleAnalysis { meta: None, hash: None, wav: Vec::new(), problem: named(problem) }
        }
    }
}

#[wasm_bindgen]
#[must_use]
pub fn stored_sample_matches(bytes: &[u8], key: &str, frames: u32, channels: u8) -> bool {
    key.strip_prefix("blobs/")
        .is_some_and(|hash| lp_editor::samples::stored_matches(bytes, hash, frames, channels))
}

#[wasm_bindgen]
pub struct Core {
    editor: Paced,
    port: HostPort,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core").finish_non_exhaustive()
    }
}

#[wasm_bindgen]
impl Core {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(port: HostPort, entropy: &[u32]) -> Self {
        let bits = entropy.iter().fold(0, |bits, word| bits << 32 | u64::from(*word));
        Self { editor: Paced::new(Editor::new(Entropy(bits))), port }
    }

    pub fn dispatch(&mut self, action: &str) -> bool {
        let port = &self.port;
        self.editor.dispatch_json(action, &mut |output| port.deliver(output));
        self.editor.is_waiting()
    }

    pub fn settle(&mut self) {
        let output = self.editor.settle();
        self.port.deliver(output);
    }

    pub fn state(&mut self) -> Vec<String> {
        let (applied, state) = self.editor.state();
        self.port.deliver(applied);
        state.iter().filter_map(|event| serde_json::to_string(event).ok()).collect()
    }

    pub fn engine_reply(&mut self, records: &[u8]) {
        let output = self.editor.engine_reply(records);
        self.port.deliver(output);
    }

    pub fn listed(&mut self, keys: Vec<String>) {
        self.respond(HostResponse::Listed { outcome: ListOutcome::Keys(keys) });
    }

    pub fn list_failed(&mut self) {
        self.respond(HostResponse::Listed { outcome: ListOutcome::Failed });
    }

    pub fn read(&mut self, key: String, bytes: Vec<u8>) {
        self.respond(HostResponse::Read { key, outcome: ReadOutcome::Stored(bytes) });
    }

    pub fn read_missing(&mut self, key: String) {
        self.respond(HostResponse::Read { key, outcome: ReadOutcome::Missing });
    }

    pub fn read_failed(&mut self, key: String) {
        self.respond(HostResponse::Read { key, outcome: ReadOutcome::Failed });
    }

    pub fn deleted(&mut self, key: String, ok: bool) {
        self.respond(HostResponse::Deleted { key, ok });
    }

    pub fn written(&mut self, key: String, ok: bool) {
        self.respond(HostResponse::Written { key, ok });
    }

    pub fn replaced(&mut self, to: String, ok: bool) {
        self.respond(HostResponse::Replaced { to, ok });
    }

    pub fn sample_analysed(&mut self, meta: &str) {
        let response = serde_json::from_str(meta)
            .map_or(HostResponse::SampleFailed { problem: SampleProblem::DecoderFailed }, |meta| {
                HostResponse::SampleAnalysed { meta }
            });
        self.respond(response);
    }

    pub fn kit_analysed(&mut self, kit: String, files: Vec<String>, metas: Vec<String>) {
        let parsed: Result<Vec<_>, _> =
            metas.into_iter().map(|meta| serde_json::from_str(&meta)).collect();
        let response = match parsed {
            Ok(metas) if metas.len() == files.len() => {
                HostResponse::KitAnalysed { kit, samples: files.into_iter().zip(metas).collect() }
            }
            Ok(_) | Err(_) => HostResponse::SampleFailed { problem: SampleProblem::KitUnavailable },
        };
        self.respond(response);
    }

    pub fn storage_estimated(&mut self, usage: f64, quota: f64) {
        let whole =
            |bytes: f64| format!("{:.0}", bytes.max(0.0)).parse::<u64>().unwrap_or(u64::MAX);
        self.respond(HostResponse::StorageEstimated { usage: whole(usage), quota: whole(quota) });
    }

    pub fn sample_failed(&mut self, problem: &str) {
        let problem = serde_json::from_value(serde_json::Value::String(problem.to_owned()))
            .unwrap_or(SampleProblem::DecoderFailed);
        self.respond(HostResponse::SampleFailed { problem });
    }

    pub fn file_picked(&mut self, bytes: Vec<u8>) {
        self.respond(HostResponse::FilePicked { bytes });
    }

    pub fn render_ready(&mut self, run: u32) {
        self.respond(HostResponse::RenderReady { run });
    }

    fn respond(&mut self, response: HostResponse) {
        let output = self.editor.host_response(response);
        self.port.deliver(output);
    }
}
