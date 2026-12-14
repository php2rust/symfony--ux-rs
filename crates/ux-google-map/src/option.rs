//! The `Symfony\UX\Map\Bridge\Google\Option` namespace.
//!
//! Upstream: none

pub mod control_position;
pub mod fullscreen_control_options;
pub mod gesture_handling;
pub mod map_type_control_options;
pub mod map_type_control_style;
pub mod street_view_control_options;
pub mod zoom_control_options;

pub use control_position::ControlPosition;
pub use fullscreen_control_options::FullscreenControlOptions;
pub use gesture_handling::GestureHandling;
pub use map_type_control_options::MapTypeControlOptions;
pub use map_type_control_style::MapTypeControlStyle;
use php_value::Value;
pub use street_view_control_options::StreetViewControlOptions;
use symfony_ux_map::{Error, args};
pub use zoom_control_options::ZoomControlOptions;

/// `$enum::from($value)` for an int-backed enum: the case whose value is
/// `value`.
pub(crate) fn int_case<T: Copy>(
    class: &str,
    cases: &[T],
    value_of: fn(T) -> i64,
    value: &Value,
) -> Result<T, Error> {
    let value = args::typed(&format!("{class}::from"), 1, "value", "int", value)?;
    let Value::Int(int) = value else {
        return Err(args::type_error(
            &format!("{class}::from"),
            1,
            "value",
            "int",
            &value,
        ));
    };
    cases
        .iter()
        .copied()
        .find(|case| value_of(*case) == int)
        .ok_or_else(|| {
            Error::new(
                "ValueError",
                format!("{int} is not a valid backing value for enum {class}"),
            )
        })
}

/// `$enum::from($value)` for a string-backed enum.
pub(crate) fn string_case<T: Copy>(
    class: &str,
    cases: &[T],
    value_of: fn(T) -> &'static str,
    value: &Value,
) -> Result<T, Error> {
    let value = args::typed(&format!("{class}::from"), 1, "value", "string", value)?;
    let text = args::string(&value).unwrap_or_default();
    cases
        .iter()
        .copied()
        .find(|case| value_of(*case).as_bytes() == text.as_bytes())
        .ok_or_else(|| {
            Error::new(
                "ValueError",
                format!(
                    "\"{}\" is not a valid backing value for enum {class}",
                    text.to_string_lossy()
                ),
            )
        })
}
