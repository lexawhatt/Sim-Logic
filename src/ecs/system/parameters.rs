//! Registration-time metadata shared by diagnostics, inspection and World preparation.

use std::{
    any::{TypeId, type_name},
    fmt,
};

use bevy_ecs::{resource::Resource, world::World};

use super::{Stage, SupportedSystemParamTuple, SystemSetupError, supported};
use crate::{identity::WorldFactoryId, input::Action};

/// Which data a managed parameter borrows. Different storage classes can
/// contain distinct values of the same Rust type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    /// Components on matching entities, including overlap queries.
    Query,
    /// One value owned by the current World.
    WorldResource,
    /// One value transferred on World replacement.
    ApplicationResource,
    /// One typed, stage-local event channel.
    Event,
    /// The pending stage command queue.
    Commands,
    /// The frame or fixed input snapshot for this Application's action type.
    Input,
    /// Ordered text input. Empty outside FrameUpdate.
    Text,
    /// Duration and counters for each fixed tick.
    FixedTime,
    /// Unscaled duration and pause state for the current frame.
    FrameTime,
    /// Logical size of the current frame.
    Viewport,
}

/// One declared parameter in function argument order. Inspect this metadata
/// without constructing a World or calling the System.
#[derive(Debug, Clone, Copy)]
pub struct SystemParameter {
    /// Rust type of the whole parameter, including wrappers and filters.
    pub type_name: &'static str,
    /// Storage or runtime service accessed by the parameter.
    pub kind: ParameterKind,
    /// True if the parameter can write, including a query with any mutable field.
    pub mutable: bool,
    /// True for optional World Resources. Query matching is independent.
    pub optional: bool,
    data: Option<(TypeId, &'static str)>,
    contains: Option<fn(&World) -> bool>,
}

impl SystemParameter {
    pub(super) fn new<P: ?Sized>(kind: ParameterKind, mutable: bool) -> Self {
        Self {
            type_name: type_name::<P>(),
            kind,
            mutable,
            optional: false,
            data: None,
            contains: None,
        }
    }

    pub(super) fn typed<P: ?Sized, T: 'static>(kind: ParameterKind, mutable: bool) -> Self {
        Self {
            data: Some((TypeId::of::<T>(), type_name::<T>())),
            ..Self::new::<P>(kind, mutable)
        }
    }

    pub(super) fn resource<P: ?Sized, R: Resource>(mutable: bool, optional: bool) -> Self {
        Self {
            optional,
            contains: Some(World::contains_resource::<R>),
            ..Self::typed::<P, R>(ParameterKind::WorldResource, mutable)
        }
    }
}

/// Stable position of a System within this Application's registration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemLocation {
    /// Declared execution stage.
    pub stage: Stage,
    /// Zero-based position before filtering out other Worlds.
    pub index: usize,
    /// Rust name for diagnostics. Two closures may share this name.
    pub system: &'static str,
    /// Target factory, or all Worlds for an unscoped registration diagnostic.
    pub world: Option<WorldFactoryId>,
}

impl fmt::Display for SystemLocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:?} system #{} `{}` in ",
            self.stage, self.index, self.system
        )?;
        match self.world {
            Some(world) => write!(formatter, "World #{}", world.slot()),
            None => formatter.write_str("all Worlds"),
        }
    }
}

/// One step of a declared schedule. A global System participates in every
/// World without changing the indices of later registrations.
#[derive(Debug, Clone)]
pub struct SystemRegistration {
    /// Position, System name and optional World restriction.
    pub location: SystemLocation,
    /// Parameters in declaration order.
    pub parameters: Box<[SystemParameter]>,
}

impl SystemRegistration {
    pub(crate) fn new<P: SupportedSystemParamTuple>(location: SystemLocation) -> Self {
        Self {
            location,
            parameters: <P as supported::Tuple>::parameters(),
        }
    }

    pub(crate) fn applies_to(&self, world: Option<WorldFactoryId>) -> bool {
        self.location.world.is_none() || self.location.world == world
    }

    pub(crate) fn validate<A: Action>(&self) -> Result<(), SystemSetupError> {
        let location = self.location;
        for (index, parameter) in self.parameters.iter().enumerate() {
            use ParameterKind::*;
            let allowed = match parameter.kind {
                FixedTime => location.stage == Stage::FixedUpdate,
                FrameTime | Viewport => location.stage == Stage::FrameUpdate,
                Input => location.stage != Stage::Startup,
                ApplicationResource if location.stage == Stage::Startup => {
                    return Err(SystemSetupError::StartupApplicationResourceAccess {
                        location,
                        system: location.system.to_owned(),
                    });
                }
                _ => true,
            };
            if !allowed {
                return Err(SystemSetupError::UnavailableParameter {
                    location,
                    parameter: parameter.type_name,
                });
            }
            if let (Input, Some((id, actual))) = (parameter.kind, parameter.data)
                && id != TypeId::of::<A>()
            {
                return Err(SystemSetupError::ActionMismatch {
                    location,
                    expected: type_name::<A>(),
                    actual,
                });
            }
            // Component queries can use disjoint filters. Leave their access
            // analysis to Bevy instead of treating all queries as overlapping.
            if matches!(
                parameter.kind,
                WorldResource | ApplicationResource | Event | Commands
            ) && let Some(previous) = self.parameters[..index].iter().find(|other| {
                other.kind == parameter.kind
                    && other.data.map(|(id, _)| id) == parameter.data.map(|(id, _)| id)
                    && (other.mutable || parameter.mutable)
            }) {
                return Err(SystemSetupError::AccessConflict {
                    location,
                    kind: parameter.kind,
                    first: previous.type_name,
                    second: parameter.type_name,
                });
            }
        }
        Ok(())
    }

    pub(super) fn check_resources(
        &self,
        world: &World,
        factory: WorldFactoryId,
        name: &str,
    ) -> Result<(), SystemSetupError> {
        for parameter in &self.parameters {
            if !parameter.optional
                && let (Some(contains), Some((_, resource))) = (parameter.contains, parameter.data)
                && !contains(world)
            {
                return Err(SystemSetupError::MissingWorldResource {
                    location: SystemLocation {
                        world: Some(factory),
                        ..self.location
                    },
                    world_name: name.to_owned(),
                    resource,
                });
            }
        }
        Ok(())
    }
}
