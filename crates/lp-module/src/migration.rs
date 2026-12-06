use crate::ParamId;

/// The stored values of one instance of a module.
pub trait StoredValues {
    /// The normalised value stored for a parameter, if there is one.
    fn get(&self, id: ParamId) -> Option<f32>;

    /// Stores a parameter's normalised value.
    fn set(&mut self, id: ParamId, value: f32);

    /// Forgets a parameter's value, so it takes its default.
    fn remove(&mut self, id: ParamId);
}

/// Rewrites values stored by one version of a module for the next version.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// The version that stored the values.
    pub from: u16,
    /// Rewrites them. Must not panic, whatever is stored.
    pub apply: fn(&mut dyn StoredValues),
}

impl PartialEq for Migration {
    fn eq(&self, other: &Self) -> bool {
        self.from == other.from && core::ptr::fn_addr_eq(self.apply, other.apply)
    }
}

/// Values were stored by a newer version of the module than this build has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewerVersion;
