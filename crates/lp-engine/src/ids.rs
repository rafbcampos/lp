use bytemuck::{Pod, Zeroable};

macro_rules! id {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)*) => {$(
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Pod, Zeroable,
        )]
        #[repr(transparent)]
        pub struct $name(pub $inner);

        impl $name {
            pub const NONE: Self = Self(<$inner>::MAX);

            #[must_use]
            pub fn index(self) -> usize {
                if self == Self::NONE { usize::MAX } else { usize::from(self.0) }
            }

            #[must_use]
            pub fn from_index(index: usize) -> Option<Self> {
                <$inner>::try_from(index).ok().map(Self).filter(|id| *id != Self::NONE)
            }
        }
    )*};
}

id! {
    PatternId(u16);
    ClipId(u16);
    InstrumentId(u16);
    ModuleNumber(u16);
    TrackId(u8);
    RowId(u8);
    BusId(u8);
    SlotId(u8);
    ModSlotId(u8);
    ChokeGroup(u8);
    SampleId(u16);
}
