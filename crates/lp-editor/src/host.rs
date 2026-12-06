use std::sync::Arc;

use lp_model::SampleMeta;

use crate::protocol::SampleProblem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRequest {
    List,
    Read { key: String },
    Journal { key: String, bytes: Arc<Vec<u8>> },
    Forget { key: String },
    Write { key: String, bytes: Arc<Vec<u8>> },
    Replace { from: String, to: String },
    Delete { key: String },
    SaveFile { name: String, bytes: Vec<u8> },
    PickFile,
    PickSample,
    FetchKit { kit: String, files: Vec<String> },
    KeepSample { key: String },
    EstimateStorage,
    UploadSample { sample: u16, key: String, frames: u32, channels: u8 },
    RenderNext { run: u32 },
    AppendFile { bytes: Vec<u8> },
    FinishFile { name: String, header: Vec<u8> },
    DiscardFile,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostResponse {
    Listed { outcome: ListOutcome },
    Read { key: String, outcome: ReadOutcome },
    Written { key: String, ok: bool },
    Replaced { to: String, ok: bool },
    Deleted { key: String, ok: bool },
    FilePicked { bytes: Vec<u8> },
    SampleAnalysed { meta: SampleMeta },
    KitAnalysed { kit: String, samples: Vec<(String, SampleMeta)> },
    SampleFailed { problem: SampleProblem },
    StorageEstimated { usage: u64, quota: u64 },
    RenderReady { run: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListOutcome {
    Keys(Vec<String>),
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    Stored(Vec<u8>),
    Missing,
    Failed,
}
