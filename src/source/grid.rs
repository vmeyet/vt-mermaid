//! The rows and columns mermaid's grid layout places nodes at. No diagram is laid out that way here, but mermaid
//! refuses one that writes them as anything but whole numbers.

use super::yaml::{self, Value};
use crate::error::Error;

pub(crate) const COORDINATES: [&str; 2] = ["row", "column"];

/// JavaScript's `Number.MAX_SAFE_INTEGER`.
const FURTHEST: f64 = 9_007_199_254_740_991.0;

/// Mermaid's `isValidGridCoordinate`: a whole number JavaScript holds exactly.
pub(crate) fn is_coordinate(value: &Value) -> bool {
    let Value::Number(number) = value else { return false };
    number.parse::<f64>().is_ok_and(|number| number.fract() == 0.0 && number.abs() <= FURTHEST)
}

/// Mermaid's `sanitizeGridPlacements`: every row and column under a setting's `placements` is a coordinate, whatever
/// the layout or the kind of diagram.
pub(crate) fn check_placements(config: &str) -> Result<(), Error> {
    let places = yaml::mappings(config, "placements");
    for coordinate in COORDINATES {
        if places.iter().any(|place| yaml::scalars(place, coordinate).any(|written| !is_coordinate(&written))) {
            return Err(Error::Invalid { reason: format!("a {coordinate} in the grid's placements is not a whole number") });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coordinate_is_a_whole_number_javascript_holds_exactly() {
        let coordinate = |number: &str| is_coordinate(&Value::Number(number.to_owned()));

        assert_eq!(["-1", "0", "1.0", "9007199254740991"].map(coordinate), [true; 4]);
        assert_eq!(["0.5", "9007199254740992", "1e999"].map(coordinate), [false; 3]);
        assert_eq!([Value::Text("1".to_owned()), Value::Null, Value::Bool(true)].map(|value| is_coordinate(&value)), [false; 3]);
    }

    #[test]
    fn placements_are_checked_in_yaml_and_in_a_directive() {
        let refused = |placements: &str| check_placements(&format!("---\nconfig:\n  grid:\n    placements:{placements}\n---\n")).is_err();

        assert!(!refused("\n      A: { row: 1, column: -2, verticalAlign: top }\n      row: { column: 1 }"));
        assert!(refused("\n      A: { row: 0.5 }"));
        assert!(refused(" { A: [{ row: 1 }, { column: x }] }"));
        assert!(refused(" # places\n      A:\n        - row: 1\n        - row: null"));
        assert!(check_placements(r#"%%{init: {"grid": {"placements": {"A": {"row": 0.5}}}}}%%"#).is_err());
    }

    #[test]
    fn a_row_outside_the_placements_is_not_one() {
        assert_eq!(check_placements("---\nconfig:\n  grid:\n    placements:\n      A: { row: 1 }\n  row: high\n---\n"), Ok(()));
    }
}
