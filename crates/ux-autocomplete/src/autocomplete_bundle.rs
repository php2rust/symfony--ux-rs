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
//! Upstream: symfony/ux-autocomplete src/AutocompleteBundle.php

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
        "translations/AutocompleteBundle.af.xlf",
        include_bytes!("../translations/AutocompleteBundle.af.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ar.xlf",
        include_bytes!("../translations/AutocompleteBundle.ar.xlf"),
    ),
    (
        "translations/AutocompleteBundle.az.xlf",
        include_bytes!("../translations/AutocompleteBundle.az.xlf"),
    ),
    (
        "translations/AutocompleteBundle.be.xlf",
        include_bytes!("../translations/AutocompleteBundle.be.xlf"),
    ),
    (
        "translations/AutocompleteBundle.bg.xlf",
        include_bytes!("../translations/AutocompleteBundle.bg.xlf"),
    ),
    (
        "translations/AutocompleteBundle.bs.xlf",
        include_bytes!("../translations/AutocompleteBundle.bs.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ca.xlf",
        include_bytes!("../translations/AutocompleteBundle.ca.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ckb.xlf",
        include_bytes!("../translations/AutocompleteBundle.ckb.xlf"),
    ),
    (
        "translations/AutocompleteBundle.cs.xlf",
        include_bytes!("../translations/AutocompleteBundle.cs.xlf"),
    ),
    (
        "translations/AutocompleteBundle.cy.xlf",
        include_bytes!("../translations/AutocompleteBundle.cy.xlf"),
    ),
    (
        "translations/AutocompleteBundle.da.xlf",
        include_bytes!("../translations/AutocompleteBundle.da.xlf"),
    ),
    (
        "translations/AutocompleteBundle.de.xlf",
        include_bytes!("../translations/AutocompleteBundle.de.xlf"),
    ),
    (
        "translations/AutocompleteBundle.el.xlf",
        include_bytes!("../translations/AutocompleteBundle.el.xlf"),
    ),
    (
        "translations/AutocompleteBundle.en.xlf",
        include_bytes!("../translations/AutocompleteBundle.en.xlf"),
    ),
    (
        "translations/AutocompleteBundle.es.xlf",
        include_bytes!("../translations/AutocompleteBundle.es.xlf"),
    ),
    (
        "translations/AutocompleteBundle.et.xlf",
        include_bytes!("../translations/AutocompleteBundle.et.xlf"),
    ),
    (
        "translations/AutocompleteBundle.eu.xlf",
        include_bytes!("../translations/AutocompleteBundle.eu.xlf"),
    ),
    (
        "translations/AutocompleteBundle.fa.xlf",
        include_bytes!("../translations/AutocompleteBundle.fa.xlf"),
    ),
    (
        "translations/AutocompleteBundle.fi.xlf",
        include_bytes!("../translations/AutocompleteBundle.fi.xlf"),
    ),
    (
        "translations/AutocompleteBundle.fr.xlf",
        include_bytes!("../translations/AutocompleteBundle.fr.xlf"),
    ),
    (
        "translations/AutocompleteBundle.gl.xlf",
        include_bytes!("../translations/AutocompleteBundle.gl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.he.xlf",
        include_bytes!("../translations/AutocompleteBundle.he.xlf"),
    ),
    (
        "translations/AutocompleteBundle.hr.xlf",
        include_bytes!("../translations/AutocompleteBundle.hr.xlf"),
    ),
    (
        "translations/AutocompleteBundle.hu.xlf",
        include_bytes!("../translations/AutocompleteBundle.hu.xlf"),
    ),
    (
        "translations/AutocompleteBundle.hy.xlf",
        include_bytes!("../translations/AutocompleteBundle.hy.xlf"),
    ),
    (
        "translations/AutocompleteBundle.id.xlf",
        include_bytes!("../translations/AutocompleteBundle.id.xlf"),
    ),
    (
        "translations/AutocompleteBundle.it.xlf",
        include_bytes!("../translations/AutocompleteBundle.it.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ja.xlf",
        include_bytes!("../translations/AutocompleteBundle.ja.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ko.xlf",
        include_bytes!("../translations/AutocompleteBundle.ko.xlf"),
    ),
    (
        "translations/AutocompleteBundle.lb.xlf",
        include_bytes!("../translations/AutocompleteBundle.lb.xlf"),
    ),
    (
        "translations/AutocompleteBundle.lt.xlf",
        include_bytes!("../translations/AutocompleteBundle.lt.xlf"),
    ),
    (
        "translations/AutocompleteBundle.lv.xlf",
        include_bytes!("../translations/AutocompleteBundle.lv.xlf"),
    ),
    (
        "translations/AutocompleteBundle.mk.xlf",
        include_bytes!("../translations/AutocompleteBundle.mk.xlf"),
    ),
    (
        "translations/AutocompleteBundle.mn.xlf",
        include_bytes!("../translations/AutocompleteBundle.mn.xlf"),
    ),
    (
        "translations/AutocompleteBundle.my.xlf",
        include_bytes!("../translations/AutocompleteBundle.my.xlf"),
    ),
    (
        "translations/AutocompleteBundle.nb.xlf",
        include_bytes!("../translations/AutocompleteBundle.nb.xlf"),
    ),
    (
        "translations/AutocompleteBundle.nl.xlf",
        include_bytes!("../translations/AutocompleteBundle.nl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.nn.xlf",
        include_bytes!("../translations/AutocompleteBundle.nn.xlf"),
    ),
    (
        "translations/AutocompleteBundle.no.xlf",
        include_bytes!("../translations/AutocompleteBundle.no.xlf"),
    ),
    (
        "translations/AutocompleteBundle.pl.xlf",
        include_bytes!("../translations/AutocompleteBundle.pl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.pt.xlf",
        include_bytes!("../translations/AutocompleteBundle.pt.xlf"),
    ),
    (
        "translations/AutocompleteBundle.pt_BR.xlf",
        include_bytes!("../translations/AutocompleteBundle.pt_BR.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ro.xlf",
        include_bytes!("../translations/AutocompleteBundle.ro.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ru.xlf",
        include_bytes!("../translations/AutocompleteBundle.ru.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sk.xlf",
        include_bytes!("../translations/AutocompleteBundle.sk.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sl.xlf",
        include_bytes!("../translations/AutocompleteBundle.sl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sq.xlf",
        include_bytes!("../translations/AutocompleteBundle.sq.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sr_Cyrl.xlf",
        include_bytes!("../translations/AutocompleteBundle.sr_Cyrl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sr_Latn.xlf",
        include_bytes!("../translations/AutocompleteBundle.sr_Latn.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sr_RS.xlf",
        include_bytes!("../translations/AutocompleteBundle.sr_RS.xlf"),
    ),
    (
        "translations/AutocompleteBundle.sv.xlf",
        include_bytes!("../translations/AutocompleteBundle.sv.xlf"),
    ),
    (
        "translations/AutocompleteBundle.th.xlf",
        include_bytes!("../translations/AutocompleteBundle.th.xlf"),
    ),
    (
        "translations/AutocompleteBundle.tl.xlf",
        include_bytes!("../translations/AutocompleteBundle.tl.xlf"),
    ),
    (
        "translations/AutocompleteBundle.tr.xlf",
        include_bytes!("../translations/AutocompleteBundle.tr.xlf"),
    ),
    (
        "translations/AutocompleteBundle.uk.xlf",
        include_bytes!("../translations/AutocompleteBundle.uk.xlf"),
    ),
    (
        "translations/AutocompleteBundle.ur.xlf",
        include_bytes!("../translations/AutocompleteBundle.ur.xlf"),
    ),
    (
        "translations/AutocompleteBundle.uz.xlf",
        include_bytes!("../translations/AutocompleteBundle.uz.xlf"),
    ),
    (
        "translations/AutocompleteBundle.vi.xlf",
        include_bytes!("../translations/AutocompleteBundle.vi.xlf"),
    ),
    (
        "translations/AutocompleteBundle.zh.xlf",
        include_bytes!("../translations/AutocompleteBundle.zh.xlf"),
    ),
    (
        "translations/AutocompleteBundle.zh_CN.xlf",
        include_bytes!("../translations/AutocompleteBundle.zh_CN.xlf"),
    ),
    (
        "translations/AutocompleteBundle.zh_TW.xlf",
        include_bytes!("../translations/AutocompleteBundle.zh_TW.xlf"),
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
