/// Narrow enough for a window of 1280 px, and wide enough for the beat grid editor's tools.
pub const MIN_WIDTH_PX: u16 = 340;
/// Past this the text runs too wide to read. A window can allow less: half of it at most.
pub const MAX_WIDTH_PX: u16 = 720;

pub fn clamp_width(width_px: u16) -> u16 {
    width_px.clamp(MIN_WIDTH_PX, MAX_WIDTH_PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_stays_inside_its_bounds() {
        assert_eq!(clamp_width(0), 340);
        assert_eq!(clamp_width(500), 500);
        assert_eq!(clamp_width(5000), 720);
    }
}
