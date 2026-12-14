//! Port of `Symfony\UX\Pagination\Navigation\PageLink`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Navigation/PageLink.php

/// `final class PageLink`: a page link, or a gap between page links.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public $isCurrent and $isGap properties"
)]
pub struct PageLink {
    /// `$page` (0 for a gap).
    pub page: i64,
    /// `$url` (`''` for a gap).
    pub url: String,
    /// `$isCurrent`.
    pub is_current: bool,
    /// `$isGap`.
    pub is_gap: bool,
}

impl PageLink {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Navigation\\PageLink";

    /// `new PageLink($page, $url, $isCurrent, $isGap)`.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's constructor parameters"
    )]
    pub fn new(page: i64, url: impl Into<String>, is_current: bool, is_gap: bool) -> Self {
        Self {
            page,
            url: url.into(),
            is_current,
            is_gap,
        }
    }

    /// `getPage()`.
    #[must_use]
    pub const fn get_page(&self) -> i64 {
        self.page
    }

    /// `getUrl()`.
    #[must_use]
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// `isCurrent()`.
    #[must_use]
    pub const fn is_current(&self) -> bool {
        self.is_current
    }

    /// `isGap()`.
    #[must_use]
    pub const fn is_gap(&self) -> bool {
        self.is_gap
    }
}
