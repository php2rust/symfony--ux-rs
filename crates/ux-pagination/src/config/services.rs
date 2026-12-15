//! Port of config/services.php: the cursor codec, the array adapter, the
//! info formatter and the paginator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination config/services.php

use php_value::PhpArray;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

use crate::adapter::ArrayPaginationAdapter;
use crate::cursor::cursor_codec::{CURSOR_CODEC_INTERFACE, CursorCodec};
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::paginator::{PAGINATOR_INTERFACE, Paginator};

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.defaults().private()?;

    services
        .set(Some("ux_pagination.cursor_codec"), Some(CursorCodec::CLASS))?
        .lazy(CURSOR_CODEC_INTERFACE)?;
    services.alias(CURSOR_CODEC_INTERFACE, "ux_pagination.cursor_codec")?;

    services
        .set(
            Some("ux_pagination.adapter.array"),
            Some(ArrayPaginationAdapter::CLASS),
        )?
        .tag("ux_pagination.adapter", PhpArray::new())?;

    services
        .set(
            Some("ux_pagination.info_formatter"),
            Some(PaginationInfoFormatter::CLASS),
        )?
        .arg("$translator", service("translator").null_on_invalid())?;

    services
        .set(Some("ux_pagination.paginator"), Some(Paginator::CLASS))?
        .arg(
            "$adapters",
            tagged_iterator("ux_pagination.adapter", None, PhpArray::new(), true),
        )?
        .arg("$requestStack", service("request_stack").null_on_invalid())?
        .arg("$urlGenerator", service("router").null_on_invalid())?
        .arg("$infoFormatter", service("ux_pagination.info_formatter"))?
        .arg("$cursorCodec", service("ux_pagination.cursor_codec"))?;

    services.alias(PAGINATOR_INTERFACE, "ux_pagination.paginator")?;

    Ok(())
}
