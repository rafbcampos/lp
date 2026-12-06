use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! id {
    ($($name:ident($inner:ty);)*) => {$(

        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
            JsonSchema,
        )]
        pub struct $name(pub $inner);

        impl $name {
            #[must_use]
            pub fn index(self) -> usize {
                usize::from(self.0)
            }

            #[must_use]
            pub fn from_index(index: usize) -> Option<Self> {
                <$inner>::try_from(index).ok().map(Self)
            }
        }
    )*};
}

id! {
    PatternId(u16);
    ClipId(u16);
    InstrumentId(u16);
    SampleId(u16);
    ParamId(u16);
    TrackId(u8);
    RowId(u8);
}

impl From<lp_module::ParamId> for ParamId {
    fn from(id: lp_module::ParamId) -> Self {
        Self(id.0)
    }
}

impl From<ParamId> for lp_module::ParamId {
    fn from(id: ParamId) -> Self {
        Self(id.0)
    }
}
