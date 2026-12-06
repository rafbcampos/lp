use alloc::boxed::Box;

use lp_module::{
    Block, Descriptor, Effect as _, Init, NoteOn, ParamBlock, Source as _, Status, Stereo,
};

use crate::ids::ModuleNumber;

macro_rules! register {
    (
        sources { $($source:ident $field:ident: $source_type:path = $source_number:literal,)* }
        effects { $($effect:ident: $effect_type:path = $effect_number:literal,)* }
    ) => {
        static MODULES: &[(ModuleNumber, &Descriptor)] = &[
            $((ModuleNumber($source_number), <$source_type>::DESCRIPTOR),)*
            $((ModuleNumber($effect_number), <$effect_type>::DESCRIPTOR),)*
        ];

        static DESCRIPTORS: &[&Descriptor] = &[
            $(<$source_type>::DESCRIPTOR,)*
            $(<$effect_type>::DESCRIPTOR,)*
        ];

        pub(crate) enum Shared {
            $($source(<$source_type as lp_module::Source>::Shared),)*
        }

        #[derive(Default)]
        pub(crate) struct Voice {
            $($field: <$source_type as lp_module::Source>::Voice,)*
        }

        impl Shared {
            pub(crate) fn build(number: ModuleNumber, init: &Init) -> Option<Self> {
                match number.0 {
                    $($source_number => Some(Self::$source(<$source_type>::build(init))),)*
                    _ => None,
                }
            }

            pub(crate) fn descriptor(&self) -> &'static Descriptor {
                match self {
                    $(Self::$source(_) => <$source_type>::DESCRIPTOR,)*
                }
            }

            pub(crate) fn update(&mut self, ctx: &Block, params: &ParamBlock) {
                match self {
                    $(Self::$source(shared) => <$source_type>::update(shared, ctx, params),)*
                }
            }

            pub(crate) fn has_post(&self) -> bool {
                match self {
                    $(Self::$source(_) => <$source_type as lp_module::Source>::POST,)*
                }
            }

            pub(crate) fn post(&mut self, ctx: &Block, params: &ParamBlock, io: &mut Stereo) -> Status {
                match self {
                    $(Self::$source(shared) => <$source_type>::post(shared, ctx, params, io),)*
                }
            }
        }

        impl Voice {
            pub(crate) fn reset(&mut self, shared: &Shared) {
                match shared {
                    $(Shared::$source(_) => self.$field = Default::default(),)*
                }
            }

            pub(crate) fn note_on(&mut self, shared: &Shared, note: &NoteOn, params: &ParamBlock) {
                match shared {
                    $(Shared::$source(shared) => {
                        <$source_type>::note_on(&mut self.$field, shared, note, params);
                    })*
                }
            }

            pub(crate) fn position(&self, shared: &Shared) -> Option<u32> {
                match shared {
                    $(Shared::$source(_) => <$source_type>::position(&self.$field),)*
                }
            }

            pub(crate) fn note_off(&mut self, shared: &Shared) {
                match shared {
                    $(Shared::$source(_) => <$source_type>::note_off(&mut self.$field),)*
                }
            }

            pub(crate) fn render(
                &mut self,
                shared: &Shared,
                ctx: &Block,
                params: &ParamBlock,
                out: &mut Stereo,
            ) -> Status {
                match shared {
                    $(Shared::$source(shared) => {
                        <$source_type>::render(&mut self.$field, shared, ctx, params, out)
                    })*
                }
            }
        }

        pub(crate) enum Effect {
            $($effect(Box<$effect_type>),)*
        }

        impl Effect {
            pub(crate) fn build(number: ModuleNumber, init: &Init) -> Option<Self> {
                match number.0 {
                    $($effect_number => Some(Self::$effect(Box::new(<$effect_type>::build(init)))),)*
                    _ => None,
                }
            }

            pub(crate) fn descriptor(&self) -> &'static Descriptor {
                match self {
                    $(Self::$effect(_) => <$effect_type>::DESCRIPTOR,)*
                }
            }

            pub(crate) fn reset(&mut self) {
                match self {
                    $(Self::$effect(effect) => effect.reset(),)*
                }
            }

            pub(crate) fn process(
                &mut self,
                ctx: &Block,
                params: &ParamBlock,
                io: &mut Stereo,
                sidechain: Option<(&[f32], &[f32])>,
            ) -> Status {
                match self {
                    $(Self::$effect(effect) => effect.process(ctx, params, io, sidechain),)*
                }
            }

            pub(crate) fn meter(&self) -> Option<f32> {
                match self {
                    $(Self::$effect(effect) => effect.meter(),)*
                }
            }
        }
    };
}

include!("../../../modules/registry.rs");

#[must_use]
pub fn modules() -> &'static [&'static Descriptor] {
    DESCRIPTORS
}

#[must_use]
pub fn module(id: &str) -> Option<&'static Descriptor> {
    MODULES.iter().find(|(_, module)| module.id == id).map(|(_, module)| *module)
}

pub(crate) fn descriptor(number: ModuleNumber) -> Option<&'static Descriptor> {
    MODULES.iter().find(|(known, _)| *known == number).map(|(_, module)| *module)
}

#[must_use]
pub fn module_number(id: &str) -> Option<ModuleNumber> {
    MODULES.iter().find(|(_, module)| module.id == id).map(|(number, _)| *number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_follows_the_descriptor_rules() {
        for module in modules() {
            assert_eq!(module.check(), Ok(()), "{}", module.id);
        }
    }

    #[test]
    fn module_numbers_and_ids_are_unique() {
        for (index, (number, module)) in MODULES.iter().enumerate() {
            let later = MODULES.iter().skip(index + 1);
            assert!(later.clone().all(|(other, _)| other != number), "{number:?}");
            assert!(later.clone().all(|(_, other)| other.id != module.id), "{}", module.id);
        }
    }
}
