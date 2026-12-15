//! `LayoutResolver`: derives the srcset candidates, the sizes attribute
//! and the layout styles. Ported (upstream) from unpic
//! (packages/core/src/base.ts).
//!
//! Upstream: symfony/ux-image src/Renderer/LayoutResolver.php

use crate::layout::Layout;

/// `final class LayoutResolver`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutResolver {
    resolutions: Vec<i64>,
}

impl Default for LayoutResolver {
    fn default() -> Self {
        Self::new(Self::DEFAULT_RESOLUTIONS.to_vec())
    }
}

impl LayoutResolver {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Renderer\\LayoutResolver";

    /// Common screen widths. These will be filtered according to the image
    /// size and layout.
    pub const DEFAULT_RESOLUTIONS: [i64; 15] = [
        6016, // 6K
        5120, // 5K
        4480, // 4.5K
        3840, // 4K
        3200, // QHD+
        2560, // WQXGA
        2048, // QXGA
        1920, // 1080p
        1668, // Various iPads
        1280, // 720p
        1080, // iPhone 6-8 Plus
        960,  // older horizontal phones
        828,  // iPhone XR/11
        750,  // iPhone 6-8
        640,  // older and lower-end phones
    ];

    /// `new`: the constructor.
    pub const fn new(resolutions: Vec<i64>) -> Self {
        Self { resolutions }
    }

    /// `breakpoints($layout, $width)`: ascending, deduplicated.
    pub fn breakpoints(&self, layout: Layout, width: Option<i64>) -> Vec<i64> {
        let mut candidates = match (layout, width) {
            (Layout::FullWidth, _) => self.resolutions.clone(),
            (_, None) => return Vec::new(),
            (Layout::Fixed, Some(width)) => vec![width, width * 2],
            (Layout::Constrained, Some(width)) => {
                let doubled = width * 2;
                let mut candidates = vec![width, doubled];
                candidates.extend(self.resolutions.iter().filter(|w| **w < doubled));
                candidates
            }
        };
        candidates.sort_unstable();
        candidates.dedup();
        candidates
    }

    /// `sizes($layout, $width)`.
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub fn sizes(&self, layout: Layout, width: Option<i64>) -> Option<String> {
        match (layout, width) {
            (Layout::FullWidth, _) => Some("100vw".to_owned()),
            (_, None) => None,
            (Layout::Fixed, Some(width)) => Some(format!("{width}px")),
            (Layout::Constrained, Some(width)) => {
                Some(format!("(min-width: {width}px) {width}px, 100vw"))
            }
        }
    }

    /// `style($layout, $width, $height, $objectFit)`.
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub fn style(
        &self,
        layout: Layout,
        width: Option<i64>,
        height: Option<i64>,
        object_fit: &str,
    ) -> Vec<(String, String)> {
        let mut style = Style(vec![("object-fit".to_owned(), object_fit.to_owned())]);
        let ratio = match (width, height) {
            (Some(width), Some(height)) => Some(format!("{width} / {height}")),
            _ => None,
        };
        let px = |value: Option<i64>| value.map(|value| format!("{value}px"));

        match layout {
            Layout::Fixed => {
                style.add("width", px(width));
                style.add("height", px(height));
            }
            Layout::Constrained => {
                style.add("max-width", px(width));
                style.add("max-height", px(height));
                style.add("aspect-ratio", ratio.clone());
                style.set("width", "100%");
                // width/height attrs imply a fixed CSS height (browser hint); "height: auto" restores aspect-ratio.
                if ratio.is_some() {
                    style.set("height", "auto");
                }
            }
            Layout::FullWidth => {
                style.set("width", "100%");
                if let Some(ratio) = ratio {
                    style.set("aspect-ratio", &ratio);
                    style.set("height", "auto");
                } else if let Some(height) = px(height) {
                    style.set("height", &height);
                }
            }
        }
        style.0
    }
}

/// An ordered PHP array of CSS properties.
struct Style(Vec<(String, String)>);

impl Style {
    /// `$style += array_filter([$name => $value])`.
    fn add(&mut self, name: &str, value: Option<String>) {
        if let Some(value) = value.filter(|value| !value.is_empty())
            && !self.0.iter().any(|(property, _)| property == name)
        {
            self.0.push((name.to_owned(), value));
        }
    }

    /// `$style[$name] = $value`.
    fn set(&mut self, name: &str, value: &str) {
        match self.0.iter_mut().find(|(property, _)| property == name) {
            Some((_, old)) => value.clone_into(old),
            None => self.0.push((name.to_owned(), value.to_owned())),
        }
    }
}
