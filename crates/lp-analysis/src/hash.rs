use crate::audio::Audio;

const SAMPLES_PER_UPDATE: usize = 4_096;
const BYTES_PER_SAMPLE: usize = size_of::<f32>();

#[must_use]
pub fn hash(audio: &Audio) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&[audio.channels().count_byte()]);
    let mut bytes = [0_u8; SAMPLES_PER_UPDATE * BYTES_PER_SAMPLE];
    for samples in audio.samples().chunks(SAMPLES_PER_UPDATE) {
        let used = samples.len() * BYTES_PER_SAMPLE;
        for (target, sample) in bytes.as_chunks_mut::<BYTES_PER_SAMPLE>().0.iter_mut().zip(samples)
        {
            *target = sample.to_le_bytes();
        }
        hasher.update(&bytes[..used]);
    }
    hasher.finalize().to_hex().to_string()
}
