register! {
    sources {
        Va va: lp_mod_va::Va = 0,
        Drum drum: lp_mod_drum::Drum = 1,
        Fm fm: lp_mod_fm::Fm = 10,
        Wavetable wavetable: lp_mod_wavetable::Wavetable = 11,
        Acid acid: lp_mod_acid::Acid = 9,
        PhysicalModel physical: lp_mod_string::PhysicalModel = 12,
        Pad pad: lp_mod_pad::Pad = 13,
        Sampler sampler: lp_mod_sampler::Sampler = 17,
    }
    effects {
        Reverb: lp_mod_reverb::Reverb = 2,
        Delay: lp_mod_delay::Delay = 3,
        Chorus: lp_mod_chorus::Chorus = 4,
        Drive: lp_mod_drive::Drive = 5,
        Distortion: lp_mod_distortion::Distortion = 6,
        Filter: lp_mod_filter::Filter = 7,
        Compressor: lp_mod_compressor::Compressor = 8,
        Space: lp_mod_space::Space = 14,
        Resonator: lp_mod_resonator::Resonator = 15,
        Grain: lp_mod_grain::Grain = 16,
    }
}
