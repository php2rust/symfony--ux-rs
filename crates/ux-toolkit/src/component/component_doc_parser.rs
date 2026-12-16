//! `ComponentDocParser`: the documented props and blocks of a component
//! template.
//!
//! Upstream: symfony/ux-toolkit src/Component/ComponentDocParser.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments are shared (Rc), as PHP shares objects"
)]

use std::rc::Rc;

use twig::Environment;

use crate::component::block::Block;
use crate::component::component_doc::ComponentDoc;
use crate::component::component_doc_scanner::ComponentDocScanner;
use crate::component::prop::Prop;
use crate::component::props_declaration_parser::PropsDeclarationParser;
use crate::exception::Result;

/// `final class ComponentDocParser`.
#[derive(Debug, Clone)]
pub struct ComponentDocParser {
    props_declaration_parser: PropsDeclarationParser,
    scanner: ComponentDocScanner,
}

impl Default for ComponentDocParser {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ComponentDocParser {
    /// `new ComponentDocParser($twig)`.
    pub fn new(twig: Option<Rc<Environment>>) -> Self {
        Self {
            props_declaration_parser: PropsDeclarationParser::new(twig.clone()),
            scanner: ComponentDocScanner::new(twig),
        }
    }

    /// `parse($source)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a prop or block whose name is
    /// invalid.
    pub fn parse(&self, source: &str) -> Result<ComponentDoc> {
        let mut props = Vec::new();
        if let Some(declaration) = self.props_declaration_parser.parse(source) {
            for prop in declaration.props {
                let (r#type, description) = ComponentDocScanner::split_type_and_description(
                    prop.documentation.as_deref().unwrap_or_default(),
                );
                props.push(Prop::new(prop.name, r#type, description, prop.default)?);
            }
        }

        let mut blocks = Vec::new();
        for block in self.scanner.scan_blocks(source).docs {
            blocks.push(Block::new(block.name, block.description)?);
        }

        Ok(ComponentDoc { props, blocks })
    }
}
