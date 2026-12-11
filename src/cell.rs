/// `value` as a cell coordinate or size, `u16::MAX` past it: counts, widths and heights are bounded long before that, so
/// it fits.
pub(crate) fn cell(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_past_the_last_cell_stays_on_it() {
        assert_eq!((cell(12), cell(usize::MAX)), (12, u16::MAX));
    }
}
