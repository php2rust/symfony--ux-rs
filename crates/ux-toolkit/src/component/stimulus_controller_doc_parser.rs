//! `StimulusControllerDocParser`: the API reference of a Stimulus
//! controller, from its source and docblock tags.
//!
//! Upstream: symfony/ux-toolkit src/Component/StimulusControllerDocParser.php

use crate::component::stimulus_controller::StimulusController;
use crate::component::stimulus_controller_doc::{
    StimulusControllerAction, StimulusControllerClass, StimulusControllerDoc,
    StimulusControllerOutlet, StimulusControllerTarget, StimulusControllerValue,
};
use crate::component::stimulus_controller_source::{StimulusControllerSource, described};

/// `final class StimulusControllerDocParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StimulusControllerDocParser;

impl StimulusControllerDocParser {
    /// `parse($source, $identifier)`.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn parse(self, source: &str, identifier: &str) -> StimulusControllerDoc {
        let controller = StimulusControllerSource::new(source);
        let tags = controller.tags();

        // Documentation is opt-in: without any @value/@target/@action/@css-class/@outlet tag, the controller
        // exposes no API reference, even though its values/targets/classes/outlets could be read from the code.
        if tags.is_empty() {
            return StimulusControllerDoc::default();
        }

        let values = controller
            .values()
            .into_iter()
            .map(|value| StimulusControllerValue {
                attribute: StimulusController::value_attribute(identifier, &value.name),
                description: described(&tags.value, &value.name).to_owned(),
                name: value.name,
                r#type: value.r#type,
                default: value.default,
            })
            .collect();

        let targets = controller
            .targets()
            .into_iter()
            .map(|name| StimulusControllerTarget {
                description: described(&tags.target, &name).to_owned(),
                name,
            })
            .collect();

        let classes = controller
            .classes()
            .into_iter()
            .map(|name| StimulusControllerClass {
                attribute: StimulusController::class_attribute(identifier, &name),
                description: described(&tags.class, &name).to_owned(),
                name,
            })
            .collect();

        let outlets = controller
            .outlets()
            .into_iter()
            .map(|name| StimulusControllerOutlet {
                attribute: StimulusController::outlet_attribute(identifier, &name),
                description: described(&tags.outlet, &name).to_owned(),
                name,
            })
            .collect();

        let actions = tags
            .action
            .iter()
            .map(|(name, description)| StimulusControllerAction {
                name: name.clone(),
                description: description.clone(),
            })
            .collect();

        StimulusControllerDoc {
            values,
            targets,
            classes,
            outlets,
            actions,
        }
    }
}
