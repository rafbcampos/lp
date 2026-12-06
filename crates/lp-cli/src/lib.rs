#![forbid(unsafe_code)]

pub mod acknowledgements;
pub mod analysis;
pub mod generate;
pub mod golden;
pub mod laws;
pub mod loops;
pub mod module_check;
pub mod offers;
pub mod preset_file;
pub mod presets;
pub mod scale;
pub mod stress;
pub mod synthetic;
pub mod wav;

pub type Error = Box<dyn std::error::Error>;
