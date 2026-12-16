//! Port of `Symfony\UX\Turbo\Doctrine\BroadcastListener`: collects the
//! entities of a flush whose class has `#[Broadcast]` attributes, and
//! broadcasts them once the flush is done.
//!
//! The listener is an ORM event listener for `onFlush` and `postFlush`.
//! The ORM's listeners are `Send + Sync`, so the broadcaster must be too.
//! The `#[Broadcast]` attributes of a class are the ones declared with
//! [`crate::attribute::broadcast::declare_class_attributes`]; the
//! doctrine/annotations reader (`$annotationReader`) is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Doctrine/BroadcastListener.php

#![expect(
    clippy::disallowed_types,
    reason = "the broadcaster and the entities are shared (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fmt, mem};

use php_value::{Object, PhpArray, Value};
use php2rust_doctrine_event_manager::{EventArgs, EventListener, ListenerError, undefined_method};
use php2rust_doctrine_orm::event::{ManagerEventArgs, ON_FLUSH_EVENT_ARGS, POST_FLUSH_EVENT_ARGS};
use php2rust_doctrine_orm::events;

use crate::attribute::broadcast::{Broadcast, class_attributes};
use crate::broadcaster::broadcaster_interface::BroadcasterInterface;
use crate::broadcaster::doctrine_ids::{SharedEntityManager, get_identifier_values};
use crate::doctrine::class_util::get_entity_class;
use crate::error::Result;

/// `BroadcastListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Doctrine\\BroadcastListener";

/// A shared broadcaster the listener can hold.
pub type SharedBroadcaster = Arc<dyn BroadcasterInterface + Send + Sync>;

/// An `\SplObjectStorage<object, array>`: the entities, in the order they
/// were attached, each with its options.
type ObjectStorage = Vec<(Object, Vec<PhpArray>)>;

/// The listener's state.
#[derive(Default)]
struct State {
    /// `$broadcastedClasses`.
    broadcasted_classes: HashMap<String, Vec<PhpArray>>,
    /// `$createdEntities`.
    created_entities: ObjectStorage,
    /// `$updatedEntities`.
    updated_entities: ObjectStorage,
    /// `$removedEntities`.
    removed_entities: ObjectStorage,
}

/// The storage `storeEntitiesToPublish()` fills.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Storage {
    Created,
    Updated,
    Removed,
}

/// `final class BroadcastListener implements ResetInterface`.
pub struct BroadcastListener {
    broadcaster: SharedBroadcaster,
    state: Mutex<State>,
}

impl fmt::Debug for BroadcastListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BroadcastListener").finish_non_exhaustive()
    }
}

/// `$storage[$entity] = $options`: replaces the options of an entity
/// already attached, else attaches it.
fn attach(storage: &mut ObjectStorage, entity: Object, options: Vec<PhpArray>) {
    match storage
        .iter_mut()
        .find(|(known, _)| Arc::ptr_eq(known, &entity))
    {
        Some((_, known)) => *known = options,
        None => storage.push((entity, options)),
    }
}

/// `$option['id'] = $id`.
fn with_id(mut option: PhpArray, id: &PhpArray) -> PhpArray {
    option.insert("id", Value::Array(id.clone()));
    option
}

impl BroadcastListener {
    /// `new BroadcastListener($broadcaster)`.
    #[must_use]
    pub fn new(broadcaster: SharedBroadcaster) -> Self {
        Self {
            broadcaster,
            state: Mutex::new(State::default()),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the state's lists are replaced or pushed whole, so a poisoned lock holds whole values"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onFlush($eventArgs)`: collects the created, updated and removed
    /// entities.
    ///
    /// # Errors
    ///
    /// Doctrine's errors.
    pub fn on_flush(&self, event_args: &dyn EventArgs) -> Result<()> {
        let Some(args) = (event_args as &dyn Any).downcast_ref::<ManagerEventArgs>() else {
            return Ok(());
        };
        if args.class() != ON_FLUSH_EVENT_ARGS {
            return Ok(());
        }

        let em = args.get_object_manager();
        let uow = em.get_unit_of_work();
        for entity in uow.get_scheduled_entity_insertions() {
            self.store_entities_to_publish(em, entity, Storage::Created)?;
        }
        for entity in uow.get_scheduled_entity_updates() {
            self.store_entities_to_publish(em, entity, Storage::Updated)?;
        }
        for entity in uow.get_scheduled_entity_deletions() {
            self.store_entities_to_publish(em, entity, Storage::Removed)?;
        }
        Ok(())
    }

    /// `postFlush($eventArgs)`: publishes the collected changes, and
    /// resets the store.
    ///
    /// # Errors
    ///
    /// The broadcaster's and Doctrine's errors.
    pub fn post_flush(&self, event_args: &dyn EventArgs) -> Result<()> {
        let Some(args) = (event_args as &dyn Any).downcast_ref::<ManagerEventArgs>() else {
            return Ok(());
        };
        if args.class() != POST_FLUSH_EVENT_ARGS {
            return Ok(());
        }
        let em = args.get_object_manager();

        // try { ... } finally { $this->reset(); }
        let (created, updated, removed) = {
            let mut state = self.state();
            (
                mem::take(&mut state.created_entities),
                mem::take(&mut state.updated_entities),
                mem::take(&mut state.removed_entities),
            )
        };

        for (entity, options) in created {
            let entity = Value::Object(entity);
            let id = get_identifier_values(em, &entity)?;
            for option in options {
                self.broadcaster.broadcast(
                    &entity,
                    Broadcast::ACTION_CREATE,
                    &with_id(option, &id),
                )?;
            }
        }
        for (entity, options) in updated {
            let entity = Value::Object(entity);
            for option in options {
                self.broadcaster
                    .broadcast(&entity, Broadcast::ACTION_UPDATE, &option)?;
            }
        }
        for (entity, options) in removed {
            let entity = Value::Object(entity);
            for option in options {
                self.broadcaster
                    .broadcast(&entity, Broadcast::ACTION_REMOVE, &option)?;
            }
        }
        Ok(())
    }

    /// `reset()`.
    pub fn reset(&self) {
        let mut state = self.state();
        state.created_entities.clear();
        state.updated_entities.clear();
        state.removed_entities.clear();
    }

    /// `storeEntitiesToPublish($em, $entity, $objectStorage)`.
    fn store_entities_to_publish(
        &self,
        em: &SharedEntityManager,
        entity: Object,
        storage: Storage,
    ) -> Result<()> {
        let value = Value::Object(Arc::clone(&entity));
        let class = get_entity_class(&value);

        let mut options = {
            let mut state = self.state();
            state
                .broadcasted_classes
                .entry(class)
                .or_insert_with_key(|class| {
                    class_attributes(class)
                        .into_iter()
                        .map(|attribute| attribute.options)
                        .collect()
                })
                .clone()
        };
        if options.is_empty() {
            return Ok(());
        }

        if storage != Storage::Created {
            let id = get_identifier_values(em, &value)?;
            options = options
                .into_iter()
                .map(|option| with_id(option, &id))
                .collect();
        }

        let mut state = self.state();
        let target = match storage {
            Storage::Created => &mut state.created_entities,
            Storage::Updated => &mut state.updated_entities,
            Storage::Removed => &mut state.removed_entities,
        };
        attach(target, entity, options);
        drop(state);
        Ok(())
    }
}

impl EventListener for BroadcastListener {
    fn call(&self, event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        let result = match event_name {
            events::ON_FLUSH => self.on_flush(event_args),
            events::POST_FLUSH => self.post_flush(event_args),
            other => return Err(undefined_method(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as ListenerError)
    }

    fn class(&self) -> &str {
        CLASS
    }
}
