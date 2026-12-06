use alloc::vec::Vec;

pub const HEADER_BYTES: usize = 4;

pub(crate) fn append(out: &mut Vec<u8>, kind: u16, payload: &[u8]) {
    let Ok(len) = u16::try_from(payload.len()) else { return };
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
}

pub(crate) fn write(out: &mut [u8], kind: u16, payload: &[u8]) -> Option<usize> {
    let len = u16::try_from(payload.len()).ok()?;
    let size = HEADER_BYTES + payload.len();
    let (header, body) = out.get_mut(..size)?.split_at_mut_checked(HEADER_BYTES)?;
    let (kind_bytes, len_bytes) = header.split_at_mut_checked(2)?;
    kind_bytes.copy_from_slice(&kind.to_le_bytes());
    len_bytes.copy_from_slice(&len.to_le_bytes());
    body.copy_from_slice(payload);
    Some(size)
}

#[derive(Debug, Clone)]
pub(crate) struct Records<'a> {
    rest: &'a [u8],
}

impl<'a> Records<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }
}

impl<'a> Iterator for Records<'a> {
    type Item = (u16, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let (header, after_header) = self.rest.split_first_chunk::<HEADER_BYTES>()?;
        let [kind_low, kind_high, len_low, len_high] = *header;
        let kind = u16::from_le_bytes([kind_low, kind_high]);
        let len = usize::from(u16::from_le_bytes([len_low, len_high]));
        let Some((payload, rest)) = after_header.split_at_checked(len) else {
            self.rest = &[];
            return None;
        };
        self.rest = rest;
        Some((kind, payload))
    }
}
