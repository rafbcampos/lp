use serde::{Deserialize, Serialize};

use crate::{SampleId, SampleMeta, limits};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Samples(Vec<Option<SampleMeta>>);

impl Samples {
    #[must_use]
    pub fn get(&self, sample: SampleId) -> Option<&SampleMeta> {
        self.0.get(sample.index()).and_then(Option::as_ref)
    }

    pub fn get_mut(&mut self, sample: SampleId) -> Option<&mut SampleMeta> {
        self.0.get_mut(sample.index()).and_then(Option::as_mut)
    }

    pub fn iter(&self) -> impl Iterator<Item = (SampleId, &SampleMeta)> {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(index, place)| Some((SampleId::from_index(index)?, place.as_ref()?)))
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }

    #[must_use]
    pub fn places(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    #[must_use]
    pub fn find(&self, hash: &str) -> Option<SampleId> {
        self.iter().find(|(_, meta)| meta.hash == hash).map(|(sample, _)| sample)
    }

    #[must_use]
    pub fn pcm_bytes(&self) -> u64 {
        self.0.iter().flatten().map(SampleMeta::pcm_bytes).sum()
    }

    pub fn insert(&mut self, meta: SampleMeta) -> Option<SampleId> {
        if let Some(known) = self.find(&meta.hash) {
            return Some(known);
        }
        let place = self.0.iter().position(Option::is_none).unwrap_or(self.0.len());
        if place >= limits::SAMPLES {
            return None;
        }
        let sample = SampleId::from_index(place)?;
        match self.0.get_mut(place) {
            Some(hole) => *hole = Some(meta),
            None => self.0.push(Some(meta)),
        }
        Some(sample)
    }

    pub fn remove(&mut self, sample: SampleId) -> Option<SampleMeta> {
        let removed = self.0.get_mut(sample.index())?.take();
        while self.0.last().is_some_and(Option::is_none) {
            self.0.pop();
        }
        removed
    }
}

impl FromIterator<SampleMeta> for Samples {
    fn from_iter<T: IntoIterator<Item = SampleMeta>>(metas: T) -> Self {
        Self(metas.into_iter().map(Some).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(seed: u8) -> SampleMeta {
        SampleMeta {
            name: format!("sample {seed}"),
            hash: format!("{seed:02x}").repeat(32),
            frames: 100,
            channels: 1,
            peaks: Vec::new(),
            onsets: Vec::new(),
            crossings: Vec::new(),
        }
    }

    #[test]
    fn removing_a_sample_leaves_every_other_sample_where_it_was() {
        let mut samples: Samples = (0..4).map(meta).collect();
        assert_eq!(samples.remove(SampleId(1)), Some(meta(1)));
        assert_eq!(samples.get(SampleId(0)), Some(&meta(0)));
        assert_eq!(samples.get(SampleId(1)), None);
        assert_eq!(samples.get(SampleId(2)), Some(&meta(2)));
        assert_eq!(samples.get(SampleId(3)), Some(&meta(3)));
        assert_eq!(samples.count(), 3);
    }

    #[test]
    fn a_new_sample_takes_the_first_free_place_and_a_known_one_keeps_its_own() {
        let mut samples: Samples = (0..3).map(meta).collect();
        samples.remove(SampleId(1));
        assert_eq!(samples.insert(meta(9)), Some(SampleId(1)));
        assert_eq!(samples.insert(meta(2)), Some(SampleId(2)));
        assert_eq!(samples.insert(meta(8)), Some(SampleId(3)));
    }

    #[test]
    fn free_places_at_the_end_are_not_kept() {
        let mut samples: Samples = (0..3).map(meta).collect();
        samples.remove(SampleId(1));
        samples.remove(SampleId(2));
        assert_eq!(samples.places(), 1);
    }

    #[test]
    fn no_place_past_the_limit_is_given() {
        let mut samples: Samples =
            (0..limits::SAMPLES).map(|n| meta(u8::try_from(n).expect("few"))).collect();
        assert_eq!(samples.insert(meta(200)), None);
        samples.remove(SampleId(5));
        assert_eq!(samples.insert(meta(200)), Some(SampleId(5)));
    }
}
