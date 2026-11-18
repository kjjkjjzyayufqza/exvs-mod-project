//! Output buffer of the Over Boost SSBH anim v1.2 converter. EXVS Mod Project, kjjkjjzyayufqza.
//!
//! `Anim_ConvertSsbhV12` (`vsac27_Release.exe` 0x14024C680, reached from
//! `ModelDataSet::SetupNewFormat` 0x1402EE420 through `AnimSource_LoadNuanmb` 0x140233570)
//! copies the property buffers of every track, in track order and property order, into one
//! output buffer that starts at 0x4000 bytes. Before each property it aligns the write offset to
//! four bytes; when `offset + size` reaches the capacity it doubles the capacity once, then copies
//! the bytes with no bound check (0x14024CEA2). A property longer than the doubled capacity writes
//! past the buffer: heap corruption, and an access violation once the writes leave the mapped
//! pages (`mbon_capital_territory`, a 7,000-frame clip with a 126 KB rotation curve, 2026-11-15).

use ssbh_lib::formats::anim::Anim;

/// Capacity the converter starts with. A property buffer of at most this size always fits:
/// the write offset never passes the capacity, so one doubling leaves at least this much room.
pub const CONVERTER_INITIAL_CAPACITY: usize = 0x4000;

/// The converter's output buffer while property buffers are appended in converter order.
#[derive(Clone, Copy, Debug)]
pub struct ConverterBudget {
    capacity: usize,
    end: usize,
}

impl Default for ConverterBudget {
    fn default() -> Self {
        Self { capacity: CONVERTER_INITIAL_CAPACITY, end: 0 }
    }
}

impl ConverterBudget {
    fn offset(&self) -> usize {
        self.end.next_multiple_of(4)
    }

    /// Largest next property buffer the converter takes: one that reaches the capacity doubles
    /// it once, so it may end at twice the capacity.
    pub fn room(&self) -> usize {
        2 * self.capacity - self.offset()
    }

    /// Append a property buffer. Returns the headroom left, or the overflow.
    pub fn push(&mut self, size: usize) -> Result<usize, String> {
        let offset = self.offset();
        let mut capacity = self.capacity;
        if offset + size >= capacity {
            capacity *= 2;
        }
        if offset + size > capacity {
            return Err(format!(
                "{size} bytes at offset {offset} overflow the {capacity}-byte buffer of the Over Boost \
                 anim converter (Anim_ConvertSsbhV12 0x14024C680 doubles it once per property)"
            ));
        }
        self.capacity = capacity;
        self.end = offset + size;
        Ok(capacity - self.end)
    }
}

/// Replay the converter's buffer growth over an anim v1.2 file. Returns the smallest headroom
/// left after any property, or names the first property that would be written past the buffer.
pub fn check_converter_capacity(anim: &Anim) -> Result<usize, String> {
    let Anim::V12 { tracks, buffers, .. } = anim else {
        return Err("the Over Boost anim converter limit applies to anim v1.2".into());
    };
    let mut budget = ConverterBudget::default();
    let mut headroom = CONVERTER_INITIAL_CAPACITY;
    for track in &tracks.elements {
        let track_name = track.name.to_str().unwrap_or("<unnamed>");
        for property in &track.properties.elements {
            let property_name = property.name.to_str().unwrap_or("<unnamed>");
            let size = buffers
                .elements
                .get(property.buffer_index as usize)
                .ok_or_else(|| {
                    format!(
                        "track {track_name} property {property_name} names buffer {} of {}",
                        property.buffer_index,
                        buffers.elements.len()
                    )
                })?
                .elements
                .len();
            let left = budget.push(size).map_err(|e| format!("track {track_name} property {property_name}: {e}"))?;
            headroom = headroom.min(left);
        }
    }
    Ok(headroom)
}
