//! Port of `Symfony\UX\Notify\Twig\NotifyRuntime`: the `<div>` of the
//! `notify` Stimulus controller, subscribed to Mercure topics.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-notify src/Twig/NotifyRuntime.php

use std::fmt;

use mercure::ProtocolVersion;
use mercure::hub_interface::SharedHub;
use php_value::{Key, PhpArray, Value};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;

/// `NotifyRuntime::class`.
pub const CLASS: &str = "Symfony\\UX\\Notify\\Twig\\NotifyRuntime";

/// The topic when none is given.
const DEFAULT_TOPIC: &str = "https://symfony.com/notifier";

/// `final class NotifyRuntime implements RuntimeExtensionInterface`.
pub struct NotifyRuntime {
    hub: SharedHub,
    stimulus_helper: StimulusHelper,
}

impl fmt::Debug for NotifyRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NotifyRuntime").finish_non_exhaustive()
    }
}

impl NotifyRuntime {
    /// `new NotifyRuntime($hub, $stimulusHelper)`.
    #[must_use]
    pub fn new(hub: SharedHub, stimulus_helper: StimulusHelper) -> Self {
        Self {
            hub,
            stimulus_helper,
        }
    }

    /// `renderStreamNotifications($topics, $options)`: `topics` is a
    /// string or an array (`[]` for the default topic); `options` may name
    /// another controller (`data-controller`).
    ///
    /// # Errors
    ///
    /// What the Stimulus attributes throw (`json_encode()` of a value).
    pub fn render_stream_notifications(
        &self,
        topics: &Value,
        options: &PhpArray,
    ) -> Result<String, twig::Error> {
        // [] === $topics ? ['https://symfony.com/notifier'] : (array) $topics
        let topics = match topics {
            Value::Array(array) if array.is_empty() => PhpArray::list([Value::from(DEFAULT_TOPIC)]),
            Value::Array(array) => array.clone(),
            Value::Null => PhpArray::new(),
            scalar => PhpArray::list([scalar.clone()]),
        };

        let mut controllers: Vec<(Vec<u8>, PhpArray)> = Vec::new();
        if let Some(custom_controller) = options
            .get(&Key::from("data-controller"))
            .filter(|controller| !controller.is_null())
        {
            let name = custom_controller
                .to_php_string()
                .map_or_else(Vec::new, |name| name.as_bytes().to_vec());
            controllers.push((name, PhpArray::new()));
        }

        let mut values = PhpArray::new();
        values.insert("topics", Value::Array(topics));
        values.insert("hub", Value::from(self.hub.public_url()));
        // The controller subscribes with the "topic" query parameter of the protocol 0.x, and with "match" on a 1.0 hub.
        if self.speaks_protocol_v1() {
            values.insert("protocolVersion", Value::from(ProtocolVersion::V1.value()));
        }
        let name = b"@symfony/ux-notify/notify".to_vec();
        match controllers.iter_mut().find(|(known, _)| *known == name) {
            Some((_, known)) => *known = values,
            None => controllers.push((name, values)),
        }

        let stimulus_attributes = self.stimulus_helper.create_stimulus_attributes();
        for (name, controller_values) in &controllers {
            stimulus_attributes.add_controller(
                name,
                controller_values,
                &PhpArray::new(),
                &PhpArray::new(),
            )?;
        }

        let rendered = stimulus_attributes.render()?;
        Ok(format!("<div {}></div>", rendered.to_string_lossy())
            .trim()
            .to_owned())
    }

    /// `speaksProtocolV1()`.
    fn speaks_protocol_v1(&self) -> bool {
        self.hub.protocol_version() == ProtocolVersion::V1
    }
}
