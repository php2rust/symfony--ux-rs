//! Port of `Symfony\UX\Pagination\Navigation\Navigation`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Navigation/Navigation.php

use crate::exception::{Error, Result};
use crate::navigation::navigation_mode::NavigationMode;
use crate::navigation::page_link::PageLink;
use crate::navigation::pagination_url_generator::PaginationUrlGenerator;

/// `final class Navigation implements \IteratorAggregate, \Countable`:
/// the page links of a pagination.
#[derive(Debug, Clone)]
pub struct Navigation {
    current_page: i64,
    total_pages: Option<i64>,
    pagination_url_generator: PaginationUrlGenerator,
    mode: NavigationMode,
    mode_parameter: i64,
}

/// `slidingWindow()`'s array.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags of upstream's array"
)]
struct SlidingWindow {
    start: i64,
    end: i64,
    first: bool,
    first_gap: bool,
    last: bool,
    last_gap: bool,
}

/// `fixedBlocks()`'s array.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags of upstream's array"
)]
struct FixedBlocks {
    block_start: i64,
    block_end: i64,
    show_first: bool,
    first_block_end: i64,
    first_gap: bool,
    show_last: bool,
    last_block_start: i64,
    last_gap: bool,
}

/// `(int) ceil($a / $b)` for positive `b`.
const fn ceil_div(a: i64, b: i64) -> i64 {
    let quotient = a / b;
    if a % b > 0 { quotient + 1 } else { quotient }
}

impl Navigation {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Navigation\\Navigation";

    /// `new Navigation($currentPage, $totalPages, $generator, $mode, $modeParameter)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a size below 1.
    pub fn new(
        current_page: i64,
        total_pages: Option<i64>,
        pagination_url_generator: PaginationUrlGenerator,
        mode: NavigationMode,
        mode_parameter: i64,
    ) -> Result<Self> {
        if mode_parameter < 1 {
            return Err(Error::invalid_argument("Navigation size must be >= 1."));
        }
        Ok(Self {
            current_page,
            total_pages,
            pagination_url_generator,
            mode,
            mode_parameter,
        })
    }

    /// `getIterator()`: the links, in order.
    ///
    /// # Errors
    ///
    /// `NavigationTooLargeException` for a full navigation over its
    /// limit, and the URL generator's exceptions.
    pub fn links(&self) -> Result<Vec<PageLink>> {
        let Some(total_pages) = self.total_pages.filter(|total| *total >= 1) else {
            return Ok(Vec::new());
        };

        self.validate_full_navigation_size()?;

        match self.mode {
            NavigationMode::Sliding => self.sliding_links(total_pages),
            NavigationMode::Fixed => self.fixed_window(total_pages),
            NavigationMode::Full => (1..=total_pages).map(|page| self.page_link(page)).collect(),
        }
    }

    /// `count()`.
    ///
    /// # Errors
    ///
    /// `NavigationTooLargeException` for a full navigation over its
    /// limit.
    pub fn count(&self) -> Result<i64> {
        let Some(total_pages) = self.total_pages.filter(|total| *total >= 1) else {
            return Ok(0);
        };

        self.validate_full_navigation_size()?;

        Ok(0.max(match self.mode {
            NavigationMode::Full => total_pages,
            NavigationMode::Sliding => self.count_sliding(total_pages),
            NavigationMode::Fixed => self.count_fixed(total_pages),
        }))
    }

    fn validate_full_navigation_size(&self) -> Result<()> {
        if self.mode == NavigationMode::Full
            && let Some(total_pages) = self.total_pages
            && total_pages > self.mode_parameter
        {
            return Err(Error::NavigationTooLarge {
                requested_pages: total_pages,
                maximum_pages: self.mode_parameter,
            });
        }
        Ok(())
    }

    fn count_sliding(&self, total_pages: i64) -> i64 {
        let window = self.sliding_window(total_pages);
        (window.end - window.start + 1)
            + i64::from(window.first)
            + i64::from(window.first_gap)
            + i64::from(window.last)
            + i64::from(window.last_gap)
    }

    fn count_fixed(&self, total_pages: i64) -> i64 {
        let blocks = self.fixed_blocks(total_pages);
        let mut count = blocks.block_end - blocks.block_start + 1;
        if blocks.show_first {
            count += blocks.first_block_end + i64::from(blocks.first_gap);
        }
        if blocks.show_last {
            count += total_pages - blocks.last_block_start + 1 + i64::from(blocks.last_gap);
        }
        count
    }

    fn sliding_window(&self, last_page: i64) -> SlidingWindow {
        let size = self.mode_parameter;
        let before = (size - 1) / 2;
        let after = size - 1 - before;

        let mut range_start = 1.max(self.current_page - before);
        // Expand range if near edges
        let range_end = if range_start == 1 {
            last_page.min(size)
        } else {
            last_page.min(self.current_page + after)
        };
        if range_end == last_page {
            range_start = 1.max(last_page - size + 1);
        }

        SlidingWindow {
            start: range_start,
            end: range_end,
            first: range_start > 1,
            first_gap: range_start > 2,
            last: range_end < last_page,
            last_gap: range_end < last_page - 1,
        }
    }

    fn fixed_blocks(&self, last_page: i64) -> FixedBlocks {
        let block_size = self.mode_parameter;
        let current_block = ceil_div(self.current_page, block_size);
        let total_blocks = ceil_div(last_page, block_size);

        let block_start = (current_block - 1) * block_size + 1;
        let block_end = last_page.min(current_block * block_size);
        let last_block_start = (block_end + 1).max((total_blocks - 1) * block_size + 1);

        FixedBlocks {
            block_start,
            block_end,
            show_first: block_start > 1,
            first_block_end: last_page.min(block_size),
            first_gap: block_start > block_size + 1,
            show_last: block_end < last_page,
            last_block_start,
            last_gap: last_block_start > block_end + 1,
        }
    }

    fn sliding_links(&self, total_pages: i64) -> Result<Vec<PageLink>> {
        let window = self.sliding_window(total_pages);
        let mut links = Vec::new();

        // First page + ellipsis
        if window.first {
            links.push(self.page_link(1)?);
            if window.first_gap {
                links.push(Self::gap());
            }
        }

        // Main range
        for page in window.start..=window.end {
            links.push(self.page_link(page)?);
        }

        // Ellipsis + last page
        if window.last {
            if window.last_gap {
                links.push(Self::gap());
            }
            links.push(self.page_link(total_pages)?);
        }
        Ok(links)
    }

    fn fixed_window(&self, total_pages: i64) -> Result<Vec<PageLink>> {
        let blocks = self.fixed_blocks(total_pages);
        let mut links = Vec::new();

        // First block
        if blocks.show_first {
            for page in 1..=blocks.first_block_end {
                links.push(self.page_link(page)?);
            }
            if blocks.first_gap {
                links.push(Self::gap());
            }
        }

        // Current block
        for page in blocks.block_start..=blocks.block_end {
            links.push(self.page_link(page)?);
        }

        // Last block
        if blocks.show_last {
            if blocks.last_gap {
                links.push(Self::gap());
            }
            for page in blocks.last_block_start..=total_pages {
                links.push(self.page_link(page)?);
            }
        }
        Ok(links)
    }

    fn page_link(&self, page: i64) -> Result<PageLink> {
        Ok(PageLink::new(
            page,
            self.pagination_url_generator.get_url(page)?,
            page == self.current_page,
            false,
        ))
    }

    fn gap() -> PageLink {
        PageLink::new(0, "", false, true)
    }
}
