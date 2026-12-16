//! `Symfony\UX\Toolkit\Component`: the documentation of a component (its
//! props and blocks) and of its Stimulus controller.
//!
//! Upstream: none

pub mod block;
pub mod component_doc;
pub mod component_doc_parser;
pub mod component_doc_scanner;
pub mod declared_prop;
pub mod php_stan_type_validator;
pub mod prop;
pub mod props_declaration;
pub mod props_declaration_parser;
pub mod stimulus_controller;
pub mod stimulus_controller_doc;
pub mod stimulus_controller_doc_parser;
pub mod stimulus_controller_source;

pub use block::Block;
pub use component_doc::ComponentDoc;
pub use component_doc_parser::ComponentDocParser;
pub use component_doc_scanner::{BlockDoc, BlockScan, ComponentDocScanner};
pub use declared_prop::DeclaredProp;
pub use php_stan_type_validator::PhpStanTypeValidator;
pub use prop::Prop;
pub use props_declaration::PropsDeclaration;
pub use props_declaration_parser::PropsDeclarationParser;
pub use stimulus_controller::StimulusController;
pub use stimulus_controller_doc::{
    StimulusControllerAction, StimulusControllerClass, StimulusControllerDoc,
    StimulusControllerOutlet, StimulusControllerTarget, StimulusControllerValue,
};
pub use stimulus_controller_doc_parser::StimulusControllerDocParser;
pub use stimulus_controller_source::{StimulusControllerSource, StimulusTags, ValueEntry};
