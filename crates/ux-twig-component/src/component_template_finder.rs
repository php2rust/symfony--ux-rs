//! Port of `Symfony\UX\TwigComponent\ComponentTemplateFinder`: the
//! template of an anonymous component, in the components directory or
//! in a bundle's `components/` directory (`Acme:Button`).
//!
//! Upstream: symfony/ux-twig-component src/ComponentTemplateFinder.php

use twig::Error;
use twig::loader::Loader;

use crate::component_template_finder_interface::ComponentTemplateFinderInterface;

/// `ComponentTemplateFinder`.
pub struct ComponentTemplateFinder<L> {
    loader: L,
    directory: Vec<u8>,
}

impl<L: Loader> ComponentTemplateFinder<L> {
    /// `new ComponentTemplateFinder($loader, $directory)`.
    pub fn new(loader: L, directory: impl Into<Vec<u8>>) -> Self {
        Self {
            loader,
            directory: directory.into(),
        }
    }

    /// `$this->loader->exists($template) ? $template : null`.
    fn existing(&self, template: Vec<u8>) -> Option<Vec<u8>> {
        self.loader.exists(&template).then_some(template)
    }
}

/// `rtrim($text)`: the bytes PHP strips by default.
fn rtrim(text: &[u8]) -> &[u8] {
    let end = text
        .iter()
        .rposition(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b))
        .map_or(0, |i| i + 1);
    &text[..end]
}

/// `rtrim($text, '/')`.
fn rtrim_slashes(text: &[u8]) -> &[u8] {
    let end = text.iter().rposition(|&b| b != b'/').map_or(0, |i| i + 1);
    &text[..end]
}

impl<L: Loader> ComponentTemplateFinderInterface for ComponentTemplateFinder<L> {
    fn find_anonymous_component_template(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        Ok(self.find(name))
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\UX\\TwigComponent\\ComponentTemplateFinder"
    }
}

impl<L: Loader> ComponentTemplateFinder<L> {
    /// `findAnonymousComponentTemplate($name)`.
    fn find(&self, name: &[u8]) -> Option<Vec<u8>> {
        let replaced: Vec<u8> = name
            .iter()
            .map(|&b| if b == b':' { b'/' } else { b })
            .collect();
        let component_path = rtrim(&replaced);
        let mut segments = component_path
            .split(|&b| b == b'/' || b == b'\\')
            .peekable();
        if segments.peek() == Some(&b"".as_slice()) || segments.any(|segment| segment == b"..") {
            return None;
        }

        let directory = rtrim_slashes(&self.directory);

        let in_directory = |suffix: &[u8]| [directory, b"/", component_path, suffix].concat();
        if let Some(template) = self.existing(in_directory(b".html.twig")) {
            return Some(template);
        }
        if let Some(template) = self.existing(in_directory(b"/index.html.twig")) {
            return Some(template);
        }

        // explode('/', $componentPath, 2)
        let slash = component_path.iter().position(|&b| b == b'/')?;
        let (bundle, rest) = (&component_path[..slash], &component_path[slash + 1..]);

        let in_bundle = |suffix: &[u8]| [b"@", bundle, b"/components/", rest, suffix].concat();
        if let Some(template) = self.existing(in_bundle(b".html.twig")) {
            return Some(template);
        }
        self.existing(in_bundle(b"/index.html.twig"))
    }
}
