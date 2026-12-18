//! Port of `Symfony\UX\Autocomplete\AutocompleteBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Autocomplete\DependencyInjection\AutocompleteExtension` by
//! name; here the bundle returns it. Its path, the package's directory,
//! is `vendor://symfony/ux-autocomplete`, where the bundle embeds the
//! package's `templates/` (the `@Autocomplete` Twig namespace),
//! `translations/` and `config/routes.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/AutocompleteBundle.php translations/AutocompleteBundle.ar.php translations/AutocompleteBundle.bg.php translations/AutocompleteBundle.ca.php translations/AutocompleteBundle.cs.php translations/AutocompleteBundle.da.php translations/AutocompleteBundle.de.php translations/AutocompleteBundle.el.php translations/AutocompleteBundle.en.php translations/AutocompleteBundle.es.php translations/AutocompleteBundle.eu.php translations/AutocompleteBundle.fa.php translations/AutocompleteBundle.fi.php translations/AutocompleteBundle.fr.php translations/AutocompleteBundle.gl.php translations/AutocompleteBundle.hr.php translations/AutocompleteBundle.hu.php translations/AutocompleteBundle.id.php translations/AutocompleteBundle.it.php translations/AutocompleteBundle.lb.php translations/AutocompleteBundle.lt.php translations/AutocompleteBundle.nl.php translations/AutocompleteBundle.pl.php translations/AutocompleteBundle.pt.php translations/AutocompleteBundle.pt_BR.php translations/AutocompleteBundle.ro.php translations/AutocompleteBundle.ru.php translations/AutocompleteBundle.sk.php translations/AutocompleteBundle.sl.php translations/AutocompleteBundle.sr_RS.php translations/AutocompleteBundle.sv.php translations/AutocompleteBundle.tr.php translations/AutocompleteBundle.uk.php translations/AutocompleteBundle.zh_CN.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line lists file paths (zh_CN, pt_BR, sr_RS)"
)]
#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_finder::embedded;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::autocomplete_extension::AutocompleteExtension;
use crate::dependency_injection::autocomplete_form_type_pass::AutocompleteFormTypePass;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-autocomplete";

/// The package's files the bundle reads at run time, by path in the
/// package.
const FILES: &[(&str, &[u8])] = &[
    (
        "templates/autocomplete_form_theme.html.twig",
        include_bytes!("../templates/autocomplete_form_theme.html.twig"),
    ),
    (
        "translations/AutocompleteBundle.ar.php",
        include_bytes!("../translations/AutocompleteBundle.ar.php"),
    ),
    (
        "translations/AutocompleteBundle.bg.php",
        include_bytes!("../translations/AutocompleteBundle.bg.php"),
    ),
    (
        "translations/AutocompleteBundle.ca.php",
        include_bytes!("../translations/AutocompleteBundle.ca.php"),
    ),
    (
        "translations/AutocompleteBundle.cs.php",
        include_bytes!("../translations/AutocompleteBundle.cs.php"),
    ),
    (
        "translations/AutocompleteBundle.da.php",
        include_bytes!("../translations/AutocompleteBundle.da.php"),
    ),
    (
        "translations/AutocompleteBundle.de.php",
        include_bytes!("../translations/AutocompleteBundle.de.php"),
    ),
    (
        "translations/AutocompleteBundle.el.php",
        include_bytes!("../translations/AutocompleteBundle.el.php"),
    ),
    (
        "translations/AutocompleteBundle.en.php",
        include_bytes!("../translations/AutocompleteBundle.en.php"),
    ),
    (
        "translations/AutocompleteBundle.es.php",
        include_bytes!("../translations/AutocompleteBundle.es.php"),
    ),
    (
        "translations/AutocompleteBundle.eu.php",
        include_bytes!("../translations/AutocompleteBundle.eu.php"),
    ),
    (
        "translations/AutocompleteBundle.fa.php",
        include_bytes!("../translations/AutocompleteBundle.fa.php"),
    ),
    (
        "translations/AutocompleteBundle.fi.php",
        include_bytes!("../translations/AutocompleteBundle.fi.php"),
    ),
    (
        "translations/AutocompleteBundle.fr.php",
        include_bytes!("../translations/AutocompleteBundle.fr.php"),
    ),
    (
        "translations/AutocompleteBundle.gl.php",
        include_bytes!("../translations/AutocompleteBundle.gl.php"),
    ),
    (
        "translations/AutocompleteBundle.hr.php",
        include_bytes!("../translations/AutocompleteBundle.hr.php"),
    ),
    (
        "translations/AutocompleteBundle.hu.php",
        include_bytes!("../translations/AutocompleteBundle.hu.php"),
    ),
    (
        "translations/AutocompleteBundle.id.php",
        include_bytes!("../translations/AutocompleteBundle.id.php"),
    ),
    (
        "translations/AutocompleteBundle.it.php",
        include_bytes!("../translations/AutocompleteBundle.it.php"),
    ),
    (
        "translations/AutocompleteBundle.lb.php",
        include_bytes!("../translations/AutocompleteBundle.lb.php"),
    ),
    (
        "translations/AutocompleteBundle.lt.php",
        include_bytes!("../translations/AutocompleteBundle.lt.php"),
    ),
    (
        "translations/AutocompleteBundle.nl.php",
        include_bytes!("../translations/AutocompleteBundle.nl.php"),
    ),
    (
        "translations/AutocompleteBundle.pl.php",
        include_bytes!("../translations/AutocompleteBundle.pl.php"),
    ),
    (
        "translations/AutocompleteBundle.pt.php",
        include_bytes!("../translations/AutocompleteBundle.pt.php"),
    ),
    (
        "translations/AutocompleteBundle.pt_BR.php",
        include_bytes!("../translations/AutocompleteBundle.pt_BR.php"),
    ),
    (
        "translations/AutocompleteBundle.ro.php",
        include_bytes!("../translations/AutocompleteBundle.ro.php"),
    ),
    (
        "translations/AutocompleteBundle.ru.php",
        include_bytes!("../translations/AutocompleteBundle.ru.php"),
    ),
    (
        "translations/AutocompleteBundle.sk.php",
        include_bytes!("../translations/AutocompleteBundle.sk.php"),
    ),
    (
        "translations/AutocompleteBundle.sl.php",
        include_bytes!("../translations/AutocompleteBundle.sl.php"),
    ),
    (
        "translations/AutocompleteBundle.sr_RS.php",
        include_bytes!("../translations/AutocompleteBundle.sr_RS.php"),
    ),
    (
        "translations/AutocompleteBundle.sv.php",
        include_bytes!("../translations/AutocompleteBundle.sv.php"),
    ),
    (
        "translations/AutocompleteBundle.tr.php",
        include_bytes!("../translations/AutocompleteBundle.tr.php"),
    ),
    (
        "translations/AutocompleteBundle.uk.php",
        include_bytes!("../translations/AutocompleteBundle.uk.php"),
    ),
    (
        "translations/AutocompleteBundle.zh_CN.php",
        include_bytes!("../translations/AutocompleteBundle.zh_CN.php"),
    ),
];

/// `final class AutocompleteBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AutocompleteBundle;

impl AutocompleteBundle {
    /// `AutocompleteBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Autocomplete\\AutocompleteBundle";

    /// `new AutocompleteBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Self::at(&format!("vendor://{DIR}"))
    }

    /// `new AutocompleteBundle()` with `getPath()` = `path`; the
    /// package's files are embedded in the vendor directory.
    #[must_use]
    pub fn at(path: &str) -> Bundle<Self> {
        for (file, contents) in FILES {
            embedded::embed(&format!("{DIR}/{file}"), contents);
        }
        Bundle::new(Self::CLASS, Self).with_path(path.to_owned())
    }
}

impl BundleSubclass for AutocompleteBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/AutocompleteBundle.php")
    }

    /// `build($container)`.
    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(AutocompleteFormTypePass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(AutocompleteExtension::new())))
    }
}
