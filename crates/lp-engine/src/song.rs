use alloc::boxed::Box;

use crate::command::SetSongRow;

pub(crate) struct Song {
    rows: Box<[Option<SetSongRow>]>,
    length: u16,
}

impl Song {
    pub(crate) fn new(capacity: u16) -> Self {
        Self { rows: (0..capacity).map(|_| None).collect(), length: 0 }
    }

    pub(crate) fn set_row(&mut self, row: SetSongRow) {
        if let Some(place) = self.rows.get_mut(usize::from({ row.row })) {
            *place = Some(row);
        }
    }

    pub(crate) fn set_length(&mut self, rows: u16) {
        self.length = rows;
    }

    pub(crate) fn shift(&mut self, from: u16, by: i16) {
        let end = usize::from(self.length).min(self.rows.len());
        let first = usize::from(from);
        if first >= end {
            return;
        }
        if by < 0 {
            (first..end).for_each(|row| self.copy_row(row, by));
        } else {
            (first..end).rev().for_each(|row| self.copy_row(row, by));
        }
        self.length = self.length.saturating_add_signed(by);
    }

    fn copy_row(&mut self, from: usize, by: i16) {
        let row = self.rows.get(from).copied().flatten();
        let target = u16::try_from(from).ok().and_then(|from| from.checked_add_signed(by));
        let Some(target) = target else { return };
        if let Some(place) = self.rows.get_mut(usize::from(target)) {
            *place = row.map(|row| SetSongRow { row: target, ..row });
        }
    }

    pub(crate) fn row(&self, row: u16) -> Option<SetSongRow> {
        self.in_length().get(usize::from(row)).copied().flatten()
    }

    pub(crate) fn after(&self, row: u16) -> impl Iterator<Item = SetSongRow> {
        self.in_length().iter().skip(usize::from(row) + 1).copied().flatten()
    }

    fn in_length(&self) -> &[Option<SetSongRow>] {
        let length = usize::from(self.length).min(self.rows.len());
        self.rows.get(..length).unwrap_or(&[])
    }
}
