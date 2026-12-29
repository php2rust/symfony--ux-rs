//! The `Symfony\UX\Upload\Event` namespace: what the uploader tells its
//! listeners.
//!
//! Upstream: none

pub mod upload_assembled_event;
pub mod upload_failed_event;
pub mod upload_progress_event;
pub mod upload_started_event;

pub use upload_assembled_event::UploadAssembledEvent;
pub use upload_failed_event::UploadFailedEvent;
pub use upload_progress_event::UploadProgressEvent;
pub use upload_started_event::UploadStartedEvent;

/// Makes `$event` an event object that holds its state in `event`.
macro_rules! event_object {
    ($event:ident, $class:literal) => {
        impl $event {
            /// The PHP class, which is the name of the event.
            pub const CLASS: &'static str = concat!("Symfony\\UX\\Upload\\Event\\", $class);
        }

        impl symfony_event_dispatcher_contracts::EventObject for $event {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn is_propagation_stopped(&self) -> bool {
                self.event.is_propagation_stopped()
            }
        }

        impl std::ops::Deref for $event {
            type Target = symfony_event_dispatcher_contracts::Event;

            fn deref(&self) -> &Self::Target {
                &self.event
            }
        }

        impl std::ops::DerefMut for $event {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.event
            }
        }
    };
}
use event_object;
