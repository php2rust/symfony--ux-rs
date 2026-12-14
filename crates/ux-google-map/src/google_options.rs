//! Port of `Symfony\UX\Map\Bridge\Google\GoogleOptions`: the options of a
//! Google map (map id, gestures and the four controls).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/GoogleOptions.php

#![expect(
    clippy::disallowed_types,
    reason = "options are an object the map and the caller share (Arc), as PHP shares objects"
)]
#![expect(
    clippy::struct_excessive_bools,
    reason = "the PHP class has these four control flags and the double-click flag"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_ux_map::Error;
use symfony_ux_map::args::{self, CONVERTED, Param};
use symfony_ux_map::map_options_interface::MapOptionsInterface;
use symfony_ux_map::map_options_normalizer::GOOGLE_OPTIONS;

use crate::option::fullscreen_control_options::FullscreenControlOptions;
use crate::option::gesture_handling::GestureHandling;
use crate::option::map_type_control_options::MapTypeControlOptions;
use crate::option::street_view_control_options::StreetViewControlOptions;
use crate::option::zoom_control_options::ZoomControlOptions;

/// `final class GoogleOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct GoogleOptions {
    /// `$mapId`.
    pub map_id: Option<PhpString>,
    /// `$gestureHandling`.
    pub gesture_handling: GestureHandling,
    /// `$backgroundColor`.
    pub background_color: Option<PhpString>,
    /// `$disableDoubleClickZoom`.
    pub disable_double_click_zoom: bool,
    /// `$zoomControl`.
    pub zoom_control: bool,
    /// `$zoomControlOptions`.
    pub zoom_control_options: ZoomControlOptions,
    /// `$mapTypeControl`.
    pub map_type_control: bool,
    /// `$mapTypeControlOptions`.
    pub map_type_control_options: MapTypeControlOptions,
    /// `$streetViewControl`.
    pub street_view_control: bool,
    /// `$streetViewControlOptions`.
    pub street_view_control_options: StreetViewControlOptions,
    /// `$fullscreenControl`.
    pub fullscreen_control: bool,
    /// `$fullscreenControlOptions`.
    pub fullscreen_control_options: FullscreenControlOptions,
}

impl Default for GoogleOptions {
    /// `new GoogleOptions()`.
    fn default() -> Self {
        Self {
            map_id: None,
            gesture_handling: GestureHandling::Auto,
            background_color: None,
            disable_double_click_zoom: false,
            zoom_control: true,
            zoom_control_options: ZoomControlOptions::default(),
            map_type_control: true,
            map_type_control_options: MapTypeControlOptions::default(),
            street_view_control: true,
            street_view_control_options: StreetViewControlOptions::default(),
            fullscreen_control: true,
            fullscreen_control_options: FullscreenControlOptions::default(),
        }
    }
}

impl GoogleOptions {
    /// `mapId($mapId)`.
    pub fn map_id(&mut self, map_id: Option<impl Into<PhpString>>) -> &mut Self {
        self.map_id = map_id.map(Into::into);
        self
    }

    /// `hasMapId()`.
    #[must_use]
    pub const fn has_map_id(&self) -> bool {
        self.map_id.is_some()
    }

    /// `gestureHandling($gestureHandling)`.
    pub const fn gesture_handling(&mut self, gesture_handling: GestureHandling) -> &mut Self {
        self.gesture_handling = gesture_handling;
        self
    }

    /// `backgroundColor($backgroundColor)`.
    pub fn background_color(
        &mut self,
        background_color: Option<impl Into<PhpString>>,
    ) -> &mut Self {
        self.background_color = background_color.map(Into::into);
        self
    }

    /// `doubleClickZoom($enable)`.
    pub const fn double_click_zoom(&mut self, enable: bool) -> &mut Self {
        self.disable_double_click_zoom = !enable;
        self
    }

    /// `zoomControl($enable)`.
    pub const fn zoom_control(&mut self, enable: bool) -> &mut Self {
        self.zoom_control = enable;
        self
    }

    /// `zoomControlOptions($zoomControlOptions)`: also enables the
    /// control.
    pub const fn zoom_control_options(&mut self, options: ZoomControlOptions) -> &mut Self {
        self.zoom_control = true;
        self.zoom_control_options = options;
        self
    }

    /// `mapTypeControl($enable)`.
    pub const fn map_type_control(&mut self, enable: bool) -> &mut Self {
        self.map_type_control = enable;
        self
    }

    /// `mapTypeControlOptions($mapTypeControlOptions)`: also enables the
    /// control.
    pub fn map_type_control_options(&mut self, options: MapTypeControlOptions) -> &mut Self {
        self.map_type_control = true;
        self.map_type_control_options = options;
        self
    }

    /// `streetViewControl($enable)`.
    pub const fn street_view_control(&mut self, enable: bool) -> &mut Self {
        self.street_view_control = enable;
        self
    }

    /// `streetViewControlOptions($streetViewControlOptions)`: also
    /// enables the control.
    pub const fn street_view_control_options(
        &mut self,
        options: StreetViewControlOptions,
    ) -> &mut Self {
        self.street_view_control = true;
        self.street_view_control_options = options;
        self
    }

    /// `fullscreenControl($enable)`.
    pub const fn fullscreen_control(&mut self, enable: bool) -> &mut Self {
        self.fullscreen_control = enable;
        self
    }

    /// `fullscreenControlOptions($fullscreenControlOptions)`: also
    /// enables the control.
    pub const fn fullscreen_control_options(
        &mut self,
        options: FullscreenControlOptions,
    ) -> &mut Self {
        self.fullscreen_control = true;
        self.fullscreen_control_options = options;
        self
    }

    /// `GoogleOptions::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// The binding errors of `new self(...$array)`, PHP's `TypeError` and
    /// `ValueError`, and those of the nested options.
    pub fn from_array(array: &PhpArray) -> Result<Arc<dyn MapOptionsInterface>, Error> {
        Ok(Arc::new(Self::from_php_array(array)?))
    }

    /// `GoogleOptions::fromArray($array)`, as the concrete type.
    ///
    /// # Errors
    ///
    /// See [`GoogleOptions::from_array`].
    pub fn from_php_array(array: &PhpArray) -> Result<Self, Error> {
        let mut array = array.clone();
        // $array += ['zoomControl' => false, 'mapTypeControl' => false, 'streetViewControl' => false, 'fullscreenControl' => false];
        for key in [
            "zoomControl",
            "mapTypeControl",
            "streetViewControl",
            "fullscreenControl",
        ] {
            if array.get(&key.into()).is_none() {
                array.insert(key, Value::Bool(false));
            }
        }

        let zoom_control_options = if args::isset(&array, "zoomControlOptions") {
            array.insert("zoomControl", Value::Bool(true));
            Some(ZoomControlOptions::from_value(&args::get(
                &array,
                "zoomControlOptions",
            ))?)
        } else {
            None
        };

        let map_type_control_options = if args::isset(&array, "mapTypeControlOptions") {
            array.insert("mapTypeControl", Value::Bool(true));
            Some(MapTypeControlOptions::from_value(&args::get(
                &array,
                "mapTypeControlOptions",
            ))?)
        } else {
            None
        };

        let street_view_control_options = if args::isset(&array, "streetViewControlOptions") {
            array.insert("streetViewControl", Value::Bool(true));
            Some(StreetViewControlOptions::from_value(&args::get(
                &array,
                "streetViewControlOptions",
            ))?)
        } else {
            None
        };

        let fullscreen_control_options = if args::isset(&array, "fullscreenControlOptions") {
            array.insert("fullscreenControl", Value::Bool(true));
            Some(FullscreenControlOptions::from_value(&args::get(
                &array,
                "fullscreenControlOptions",
            ))?)
        } else {
            None
        };

        let gesture_handling = GestureHandling::from_value(&args::get(&array, "gestureHandling"))?;
        array.insert("gestureHandling", Value::Null);

        let values = args::call(
            &format!("{GOOGLE_OPTIONS}::__construct"),
            &[
                Param::optional("mapId", "?string", Value::Null),
                Param::optional("gestureHandling", CONVERTED, Value::Null),
                Param::optional("backgroundColor", "?string", Value::Null),
                Param::optional("disableDoubleClickZoom", "bool", Value::Bool(false)),
                Param::optional("zoomControl", "bool", Value::Bool(true)),
                Param::optional("zoomControlOptions", CONVERTED, Value::Null),
                Param::optional("mapTypeControl", "bool", Value::Bool(true)),
                Param::optional("mapTypeControlOptions", CONVERTED, Value::Null),
                Param::optional("streetViewControl", "bool", Value::Bool(true)),
                Param::optional("streetViewControlOptions", CONVERTED, Value::Null),
                Param::optional("fullscreenControl", "bool", Value::Bool(true)),
                Param::optional("fullscreenControlOptions", CONVERTED, Value::Null),
            ],
            &array,
        )?;

        Ok(Self {
            map_id: args::string(&values[0]),
            gesture_handling,
            background_color: args::string(&values[2]),
            disable_double_click_zoom: values[3].is_truthy(),
            zoom_control: values[4].is_truthy(),
            zoom_control_options: zoom_control_options.unwrap_or_default(),
            map_type_control: values[6].is_truthy(),
            map_type_control_options: map_type_control_options.unwrap_or_default(),
            street_view_control: values[8].is_truthy(),
            street_view_control_options: street_view_control_options.unwrap_or_default(),
            fullscreen_control: values[10].is_truthy(),
            fullscreen_control_options: fullscreen_control_options.unwrap_or_default(),
        })
    }
}

impl MapOptionsInterface for GoogleOptions {
    fn class(&self) -> &str {
        GOOGLE_OPTIONS
    }

    fn to_array(&self) -> PhpArray {
        let mut array = php_array![
            "mapId" => args::nullable(self.map_id.clone()),
            "gestureHandling" => self.gesture_handling.value(),
            "backgroundColor" => args::nullable(self.background_color.clone()),
            "disableDoubleClickZoom" => self.disable_double_click_zoom,
        ];

        if self.zoom_control {
            array.insert(
                "zoomControlOptions",
                Value::Array(self.zoom_control_options.to_array()),
            );
        }

        if self.map_type_control {
            array.insert(
                "mapTypeControlOptions",
                Value::Array(self.map_type_control_options.to_array()),
            );
        }

        if self.street_view_control {
            array.insert(
                "streetViewControlOptions",
                Value::Array(self.street_view_control_options.to_array()),
            );
        }

        if self.fullscreen_control {
            array.insert(
                "fullscreenControlOptions",
                Value::Array(self.fullscreen_control_options.to_array()),
            );
        }

        array
    }
}
