//! Sequential, per-World System construction and execution.

use std::{error::Error, fmt, marker::PhantomData};

use bevy_ecs::{
    component::{Component, Mutable},
    query::{QueryData, QueryFilter},
    resource::Resource,
    system::{BoxedSystem, IntoSystem, IsFunctionSystem, Res, ResMut, SystemParamFunction},
    world::World,
};

use crate::{
    collision::{CircleOverlapEntities, RectangleOverlapEntities},
    commands::{CommandEnqueueError, CommandQueue, LogicCommands},
    events::{EventReader, EventRegistry, EventWriter, WorldEvent, event_stage_failure},
    identity::{LogicEntityRef, WorldFactoryId},
    input::{Action, FixedInput, FrameInput},
    query::{Query, Single},
    render::FrameViewport,
    resources::{AppRes, AppResMut, ApplicationResourceRegistry},
    time::{FixedTime, FrameTime},
    visual::{ActiveCamera2d, Transform2d},
};

#[path = "system/parameters.rs"]
mod parameters;
pub use parameters::{ParameterKind, SystemLocation, SystemParameter, SystemRegistration};

mod supported {
    use crate::{events::EventRegistry, resources::ApplicationResourceRegistry};

    pub trait QueryData {}
    #[allow(private_interfaces)]
    pub trait Param {
        fn register_events(_registry: &mut EventRegistry) {}
        fn register_application_resources(
            _registry: &mut ApplicationResourceRegistry,
            _location: super::SystemLocation,
        ) {
        }
        fn parameter() -> super::SystemParameter;
    }
    #[allow(private_interfaces)]
    pub trait Tuple {
        fn register_events(registry: &mut EventRegistry);
        fn register_application_resources(
            registry: &mut ApplicationResourceRegistry,
            location: super::SystemLocation,
        );
        fn parameters() -> Box<[super::SystemParameter]>;
    }
}

/// Compile-time marker for the System-parameter tuples accepted by the managed
/// first-slice scheduler.
///
/// Sim;Logic implements this sealed trait for generation-checked
/// [`crate::query::Query`], [`crate::query::Single`],
/// [`crate::collision::CircleOverlapEntities`],
/// [`crate::collision::RectangleOverlapEntities`], `Res`, `ResMut`,
/// [`crate::resources::AppRes`], [`crate::resources::AppResMut`], its own
/// read-only frame parameters, and [`LogicCommands`]. Raw Bevy `Query` or
/// `Single`, raw `Entity`, and parameters with
/// initialization-time World access, including Bevy `Local<T: FromWorld>`, are
/// intentionally excluded. Typed event parameters register their channels
/// automatically when a System is added. Application Resource parameters
/// register a required type and are forbidden in Startup.
pub trait SupportedSystemParamTuple: supported::Tuple {}

impl<T: supported::Tuple> SupportedSystemParamTuple for T {}

impl supported::QueryData for () {}
impl<T: Component> supported::QueryData for &T {}
impl<T: Component> supported::QueryData for &mut T {}
impl supported::QueryData for LogicEntityRef {}
impl<D> supported::QueryData for Option<D> where D: QueryData + supported::QueryData {}

macro_rules! impl_supported_query_tuple {
    ($($parameter:ident),+) => {
        impl<$($parameter),+> supported::QueryData for ($($parameter,)+)
        where
            $($parameter: QueryData + supported::QueryData,)+
        {}
    };
}

impl_supported_query_tuple!(P0);
impl_supported_query_tuple!(P0, P1);
impl_supported_query_tuple!(P0, P1, P2);
impl_supported_query_tuple!(P0, P1, P2, P3);
impl_supported_query_tuple!(P0, P1, P2, P3, P4);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12);
impl_supported_query_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13);
impl_supported_query_tuple!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14
);
impl_supported_query_tuple!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15
);

impl<D, F> supported::Param for Query<'_, '_, D, F>
where
    D: QueryData + supported::QueryData,
    F: QueryFilter,
{
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Query, !D::IS_READ_ONLY)
    }
}
impl<D, F> supported::Param for Single<'_, '_, D, F>
where
    D: bevy_ecs::query::IterQueryData + supported::QueryData,
    F: QueryFilter,
{
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Query, !D::IS_READ_ONLY)
    }
}
impl<R: Resource> supported::Param for Res<'_, R> {
    fn parameter() -> SystemParameter {
        SystemParameter::resource::<Self, R>(false, false)
    }
}
impl<R: Resource<Mutability = Mutable>> supported::Param for ResMut<'_, R> {
    fn parameter() -> SystemParameter {
        SystemParameter::resource::<Self, R>(true, false)
    }
}
impl<R: Resource> supported::Param for Option<Res<'_, R>> {
    fn parameter() -> SystemParameter {
        SystemParameter::resource::<Self, R>(false, true)
    }
}
impl<R: Resource<Mutability = Mutable>> supported::Param for Option<ResMut<'_, R>> {
    fn parameter() -> SystemParameter {
        SystemParameter::resource::<Self, R>(true, true)
    }
}
#[allow(
    private_interfaces,
    reason = "this implementation registers a private resource requirement through a sealed hook"
)]
impl<T: Send + Sync + 'static> supported::Param for AppRes<'_, T> {
    fn register_application_resources(
        registry: &mut ApplicationResourceRegistry,
        location: SystemLocation,
    ) {
        registry.require::<T>(location);
    }

    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, T>(ParameterKind::ApplicationResource, false)
    }
}
#[allow(
    private_interfaces,
    reason = "this implementation registers a private resource requirement through a sealed hook"
)]
impl<T: Send + Sync + 'static> supported::Param for AppResMut<'_, T> {
    fn register_application_resources(
        registry: &mut ApplicationResourceRegistry,
        location: SystemLocation,
    ) {
        registry.require::<T>(location);
    }

    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, T>(ParameterKind::ApplicationResource, true)
    }
}
impl supported::Param for crate::input::FrameText<'_> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Text, false)
    }
}
impl<A: Action> supported::Param for FrameInput<'_, A> {
    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, A>(ParameterKind::Input, false)
    }
}
impl<A: Action> supported::Param for FixedInput<'_, A> {
    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, A>(ParameterKind::Input, false)
    }
}
impl<F: QueryFilter> supported::Param for CircleOverlapEntities<'_, '_, F> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Query, false)
    }
}
impl<F: QueryFilter> supported::Param for RectangleOverlapEntities<'_, '_, F> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Query, false)
    }
}
impl supported::Param for FrameTime<'_> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::FrameTime, false)
    }
}
impl supported::Param for FixedTime<'_> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::FixedTime, false)
    }
}
impl supported::Param for FrameViewport<'_> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Viewport, false)
    }
}
impl supported::Param for LogicCommands<'_> {
    fn parameter() -> SystemParameter {
        SystemParameter::new::<Self>(ParameterKind::Commands, true)
    }
}
#[allow(
    private_interfaces,
    reason = "this implementation registers events through a sealed private hook"
)]
impl<E: WorldEvent> supported::Param for EventWriter<'_, E> {
    fn register_events(registry: &mut EventRegistry) {
        registry.register::<E>();
    }

    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, E>(ParameterKind::Event, true)
    }
}
#[allow(
    private_interfaces,
    reason = "this implementation registers events through a sealed private hook"
)]
impl<E: WorldEvent> supported::Param for EventReader<'_, E> {
    fn register_events(registry: &mut EventRegistry) {
        registry.register::<E>();
    }
    fn parameter() -> SystemParameter {
        SystemParameter::typed::<Self, E>(ParameterKind::Event, false)
    }
}

#[allow(
    private_interfaces,
    reason = "this implementation is hidden with the sealed tuple trait"
)]
impl supported::Tuple for () {
    fn register_events(_registry: &mut EventRegistry) {}

    fn register_application_resources(
        _registry: &mut ApplicationResourceRegistry,
        _location: SystemLocation,
    ) {
    }

    fn parameters() -> Box<[SystemParameter]> {
        Box::new([])
    }
}

macro_rules! impl_supported_param_tuple {
    ($($parameter:ident),+) => {
        #[allow(
            private_interfaces,
            reason = "this implementation is hidden with the sealed tuple trait"
        )]
        impl<$($parameter),+> supported::Tuple for ($($parameter,)+)
        where
            $($parameter: supported::Param,)+
        {
            fn register_events(registry: &mut EventRegistry) {
                $(<$parameter as supported::Param>::register_events(registry);)+
            }

            fn register_application_resources(
                registry: &mut ApplicationResourceRegistry,
                location: SystemLocation,
            ) {
                $(<$parameter as supported::Param>::register_application_resources(
                    registry,
                    location,
                );)+
            }

            fn parameters() -> Box<[SystemParameter]> {
                Box::new([$(<$parameter as supported::Param>::parameter(),)+])
            }
        }
    };
}

impl_supported_param_tuple!(P0);
impl_supported_param_tuple!(P0, P1);
impl_supported_param_tuple!(P0, P1, P2);
impl_supported_param_tuple!(P0, P1, P2, P3);
impl_supported_param_tuple!(P0, P1, P2, P3, P4);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12);
impl_supported_param_tuple!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13);
impl_supported_param_tuple!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14
);
impl_supported_param_tuple!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15
);

pub(crate) fn register_system_events<P: SupportedSystemParamTuple>(registry: &mut EventRegistry) {
    <P as supported::Tuple>::register_events(registry);
}

pub(crate) fn register_system_application_resources<P: SupportedSystemParamTuple>(
    registry: &mut ApplicationResourceRegistry,
    location: SystemLocation,
) {
    <P as supported::Tuple>::register_application_resources(registry, location);
}

/// A user-facing System stage in the first Sim;Logic execution model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Runs once while a World candidate is still isolated.
    Startup,
    /// Runs zero or more times using the configured fixed step.
    FixedUpdate,
    /// Runs once per successful application frame when no fixed-stage
    /// transition is pending.
    FrameUpdate,
}

/// A System cannot participate in Sim;Logic's managed schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemSetupError {
    /// A scoped registration used a foreign or unknown factory handle.
    InvalidFactory {
        /// Rejected handle. The schedule remains unchanged.
        factory: WorldFactoryId,
    },
    /// Input uses a different action enum from the enclosing Application.
    ActionMismatch {
        /// Position of the invalid System.
        location: SystemLocation,
        /// Application action type.
        expected: &'static str,
        /// Action type used in the input parameter.
        actual: &'static str,
    },
    /// A runtime parameter is unavailable during the requested stage.
    UnavailableParameter {
        /// Position of the invalid System.
        location: SystemLocation,
        /// Rust type of the unavailable parameter.
        parameter: &'static str,
    },
    /// Two arguments borrow the same resource, event channel or command queue
    /// and one requires exclusive access.
    AccessConflict {
        /// Position of the invalid System.
        location: SystemLocation,
        /// Which storage is shared.
        kind: ParameterKind,
        /// Earlier parameter type.
        first: &'static str,
        /// Later parameter type.
        second: &'static str,
    },
    /// An isolated candidate lacks a required World Resource.
    MissingWorldResource {
        /// Position of the System and actual candidate factory.
        location: SystemLocation,
        /// Candidate factory's diagnostic name.
        world_name: String,
        /// Rust type of the missing Resource.
        resource: &'static str,
    },
    /// The System owns a Bevy deferred buffer such as `bevy_ecs::Commands`.
    Deferred {
        /// Bevy's diagnostic System name.
        system: String,
    },
    /// The System requests exclusive access such as `&mut bevy_ecs::World`.
    Exclusive {
        /// Bevy's diagnostic System name.
        system: String,
    },
    /// A System requests write access to interpolation-owned transforms in
    /// FrameUpdate.
    FrameTransformWrite {
        /// Original stage index and World for this diagnostic.
        location: SystemLocation,
        /// Rust System name, also available as `location.system`.
        system: String,
    },
    /// A System requests write access to the interpolation-owned camera in
    /// FrameUpdate.
    FrameCameraWrite {
        /// Original stage index and World for this diagnostic.
        location: SystemLocation,
        /// Rust System name, also available as `location.system`.
        system: String,
    },
    /// Startup requested live Application state while its World was provisional.
    StartupApplicationResourceAccess {
        /// Original stage index and World for this diagnostic.
        location: SystemLocation,
        /// Rust System name, also available as `location.system`.
        system: String,
    },
}

impl fmt::Display for SystemSetupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFactory { .. } => formatter
                .write_str("System scope must be a World factory registered on this Application"),
            Self::ActionMismatch {
                location,
                expected,
                actual,
            } => write!(
                formatter,
                "{location} uses input for `{actual}`. This Application expects `{expected}`"
            ),
            Self::UnavailableParameter {
                location,
                parameter,
            } => write!(
                formatter,
                "{location} cannot use `{parameter}` in this stage"
            ),
            Self::AccessConflict {
                location,
                kind,
                first,
                second,
            } => {
                let advice = match kind {
                    ParameterKind::WorldResource => "use a single ResMut parameter",
                    ParameterKind::ApplicationResource => "use a single AppResMut parameter",
                    ParameterKind::Event => "use EventWriter::iter to read the channel",
                    _ => "use a single Commands parameter",
                };
                write!(
                    formatter,
                    "{location} has conflicting access through `{first}` and `{second}`, {advice}"
                )
            }
            Self::MissingWorldResource {
                location,
                world_name,
                resource,
            } => write!(
                formatter,
                "{location} (`{world_name}`) requires missing World Resource `{resource}`. Insert it, scope the System or request optional access"
            ),
            Self::Deferred { system } => write!(
                formatter,
                "system `{system}` uses a deferred Bevy buffer; use Sim;Logic Commands"
            ),
            Self::Exclusive { system } => write!(
                formatter,
                "system `{system}` requests exclusive World access, which bypasses Sim;Logic"
            ),
            Self::FrameTransformWrite { location, .. } => {
                write!(formatter, "{location} requests mutable Transform2d access")
            }
            Self::FrameCameraWrite { location, .. } => write!(
                formatter,
                "{location} requests mutable ActiveCamera2d access"
            ),
            Self::StartupApplicationResourceAccess { location, .. } => write!(
                formatter,
                "{location} requests an Application Resource. Candidate Startup is isolated from live Application state"
            ),
        }
    }
}

impl Error for SystemSetupError {}

/// Where a managed System stopped. Use this to handle a failure independently
/// of Rust diagnostic wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemFailureKind {
    /// The ECS could not execute the System, for example a Single query failed.
    Execution,
    /// A fallible System returned Err.
    ReturnedError,
    /// A typed event send failed and the System did not return its own error.
    EventDelivery,
    /// The runtime could not read stage diagnostics.
    RuntimeInvariant,
}

/// A typed failure returned while running one managed System.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemRunFailure {
    kind: SystemFailureKind,
    location: SystemLocation,
    reason: String,
    first_command_error: Option<CommandEnqueueError>,
}

impl SystemRunFailure {
    fn capture(
        world: &World,
        location: SystemLocation,
        kind: SystemFailureKind,
        reason: String,
    ) -> Self {
        // A System failure takes precedence over command validation. Preserve
        // the earlier rejection before the barrier discards the entire batch.
        Self {
            kind,
            location,
            reason,
            first_command_error: world
                .get_resource::<CommandQueue>()
                .and_then(CommandQueue::first_enqueue_error),
        }
    }

    /// Returns the first command limit or reservation failure in this stage,
    /// even if an earlier System ignored it and a later one aborted. The
    /// primary failure is still reported by [`Self::kind`] and [`Self::reason`].
    /// Unavailable Startup controls and intent issuance do not reject a batch.
    pub const fn first_command_error(&self) -> Option<CommandEnqueueError> {
        self.first_command_error
    }

    /// Distinguishes a user-returned error, execution failure and event failure.
    pub const fn kind(&self) -> SystemFailureKind {
        self.kind
    }

    /// Returns the Rust type name of the failed System.
    pub fn system(&self) -> &str {
        self.location.system
    }

    /// Identifies the stage, registration index and executing World.
    pub const fn location(&self) -> SystemLocation {
        self.location
    }

    /// Returns the parameter-validation, execution, or user-returned failure text.
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for SystemRunFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} could not run: {}",
            self.location, self.reason
        )
    }
}

impl Error for SystemRunFailure {}

type ManagedSystemOutcome = Result<(), String>;
type ManagedBoxedSystem = BoxedSystem<(), ManagedSystemOutcome>;

fn completed_system((): ()) -> ManagedSystemOutcome {
    Ok(())
}

fn returned_system<E: fmt::Display>(result: Result<(), E>) -> ManagedSystemOutcome {
    result.map_err(|error| format!("returned an error: {error}"))
}

trait RecreateSystem: Send + Sync + 'static {
    fn create(&self) -> ManagedBoxedSystem;
}

struct ClonedSystemFactory<S, FunctionMarker> {
    template: S,
    marker: PhantomData<fn() -> FunctionMarker>,
}

impl<S, FunctionMarker> RecreateSystem for ClonedSystemFactory<S, FunctionMarker>
where
    S: SystemParamFunction<FunctionMarker, In = (), Out = ()> + Clone + Send + Sync + 'static,
    S::Param: SupportedSystemParamTuple,
    FunctionMarker: 'static,
{
    fn create(&self) -> ManagedBoxedSystem {
        let system = IntoSystem::<(), (), (IsFunctionSystem, FunctionMarker)>::into_system(
            self.template.clone(),
        );
        Box::new(IntoSystem::into_system(system.map(completed_system)))
    }
}

struct FallibleClonedSystemFactory<S, FunctionMarker, E> {
    template: S,
    marker: PhantomData<fn() -> (FunctionMarker, E)>,
}

impl<S, FunctionMarker, E> RecreateSystem for FallibleClonedSystemFactory<S, FunctionMarker, E>
where
    S: SystemParamFunction<FunctionMarker, In = (), Out = Result<(), E>>
        + Clone
        + Send
        + Sync
        + 'static,
    S::Param: SupportedSystemParamTuple,
    FunctionMarker: 'static,
    E: fmt::Display + 'static,
{
    fn create(&self) -> ManagedBoxedSystem {
        let system =
            IntoSystem::<(), Result<(), E>, (IsFunctionSystem, FunctionMarker)>::into_system(
                self.template.clone(),
            );
        Box::new(IntoSystem::into_system(system.map(returned_system::<E>)))
    }
}

#[derive(Default)]
pub(crate) struct StageFactories {
    factories: Vec<(SystemRegistration, Box<dyn RecreateSystem>)>,
}

impl StageFactories {
    pub(crate) fn schedule(&self) -> impl ExactSizeIterator<Item = &SystemRegistration> {
        self.factories.iter().map(|(info, _)| info)
    }

    pub(crate) fn push<FunctionMarker, S>(&mut self, registration: SystemRegistration, system: S)
    where
        S: SystemParamFunction<FunctionMarker, In = (), Out = ()> + Clone + Send + Sync + 'static,
        S::Param: SupportedSystemParamTuple,
        FunctionMarker: 'static,
    {
        self.factories.push((
            registration,
            Box::new(ClonedSystemFactory {
                template: system,
                marker: PhantomData,
            }),
        ));
    }

    pub(crate) fn push_fallible<FunctionMarker, S, E>(
        &mut self,
        registration: SystemRegistration,
        system: S,
    ) where
        S: SystemParamFunction<FunctionMarker, In = (), Out = Result<(), E>>
            + Clone
            + Send
            + Sync
            + 'static,
        S::Param: SupportedSystemParamTuple,
        FunctionMarker: 'static,
        E: fmt::Display + 'static,
    {
        self.factories.push((
            registration,
            Box::new(FallibleClonedSystemFactory {
                template: system,
                marker: PhantomData,
            }),
        ));
    }

    pub(crate) fn check_resources(
        &self,
        world: &World,
        factory: WorldFactoryId,
        name: &str,
    ) -> Result<(), SystemSetupError> {
        for registration in self
            .schedule()
            .filter(|entry| entry.applies_to(Some(factory)))
        {
            registration.check_resources(world, factory, name)?;
        }
        Ok(())
    }

    pub(crate) fn instantiate_for(
        &self,
        world: &mut World,
        stage: Stage,
        scope: Option<WorldFactoryId>,
    ) -> Result<SequentialStage, SystemSetupError> {
        let mut systems = Vec::new();
        for (registration, factory) in &self.factories {
            if !registration.applies_to(scope) {
                continue;
            }
            let mut system = factory.create();
            let writes_events = registration
                .parameters
                .iter()
                .any(|parameter| parameter.kind == ParameterKind::Event && parameter.mutable);
            let location = SystemLocation {
                stage,
                world: scope,
                ..registration.location
            };

            if system.has_deferred() {
                return Err(SystemSetupError::Deferred {
                    system: location.system.to_owned(),
                });
            }
            if system.is_exclusive() {
                return Err(SystemSetupError::Exclusive {
                    system: location.system.to_owned(),
                });
            }

            let access = system.initialize(world);
            if stage == Stage::FrameUpdate
                && world
                    .component_id::<Transform2d>()
                    .is_some_and(|component| access.combined_access().has_write(component))
            {
                return Err(SystemSetupError::FrameTransformWrite {
                    location,
                    system: location.system.to_owned(),
                });
            }
            if stage == Stage::FrameUpdate
                && world
                    .component_id::<ActiveCamera2d>()
                    .is_some_and(|component| access.combined_access().has_write(component))
            {
                return Err(SystemSetupError::FrameCameraWrite {
                    location,
                    system: location.system.to_owned(),
                });
            }

            systems.push(ManagedSystem {
                location,
                system,
                writes_events,
            });
        }

        let writes_events = systems.iter().any(|system| system.writes_events);
        Ok(SequentialStage {
            systems,
            writes_events,
        })
    }
}

#[derive(Default)]
pub(crate) struct SequentialStage {
    systems: Vec<ManagedSystem>,
    writes_events: bool,
}

struct ManagedSystem {
    location: SystemLocation,
    system: ManagedBoxedSystem,
    writes_events: bool,
}

impl SequentialStage {
    pub(crate) fn is_empty(&self) -> bool {
        self.systems.is_empty()
    }

    pub(crate) const fn writes_events(&self) -> bool {
        self.writes_events
    }

    pub(crate) fn run(&mut self, world: &mut World) -> Result<(), SystemRunFailure> {
        for managed in &mut self.systems {
            let outcome = managed
                .system
                .run_without_applying_deferred((), world)
                .map_err(|error| {
                    SystemRunFailure::capture(
                        world,
                        managed.location,
                        SystemFailureKind::Execution,
                        error.to_string(),
                    )
                })?;
            outcome.map_err(|reason| {
                SystemRunFailure::capture(
                    world,
                    managed.location,
                    SystemFailureKind::ReturnedError,
                    reason,
                )
            })?;
            if !managed.writes_events {
                continue;
            }
            match event_stage_failure(world) {
                Ok(Some(failure)) => {
                    return Err(SystemRunFailure::capture(
                        world,
                        managed.location,
                        SystemFailureKind::EventDelivery,
                        failure.to_string(),
                    ));
                }
                Ok(None) => {}
                Err(()) => {
                    return Err(SystemRunFailure::capture(
                        world,
                        managed.location,
                        SystemFailureKind::RuntimeInvariant,
                        "event failure diagnostics are unavailable".to_owned(),
                    ));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
impl StageFactories {
    fn test_registration<S, P: SupportedSystemParamTuple>(&self) -> SystemRegistration {
        SystemRegistration::new::<P>(SystemLocation {
            stage: Stage::FixedUpdate,
            index: self.factories.len(),
            system: std::any::type_name::<S>(),
            world: None,
        })
    }

    pub(crate) fn add<FunctionMarker: 'static, S>(&mut self, system: S)
    where
        S: SystemParamFunction<FunctionMarker, In = (), Out = ()> + Clone + Send + Sync + 'static,
        S::Param: SupportedSystemParamTuple,
    {
        self.push(self.test_registration::<S, S::Param>(), system);
    }

    fn add_fallible<FunctionMarker: 'static, S, E: fmt::Display + 'static>(&mut self, system: S)
    where
        S: SystemParamFunction<FunctionMarker, In = (), Out = Result<(), E>>
            + Clone
            + Send
            + Sync
            + 'static,
        S::Param: SupportedSystemParamTuple,
    {
        self.push_fallible(self.test_registration::<S, S::Param>(), system);
    }

    pub(crate) fn instantiate(
        &self,
        world: &mut World,
        stage: Stage,
    ) -> Result<SequentialStage, SystemSetupError> {
        self.instantiate_for(world, stage, None)
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::prelude::{ResMut, Resource};

    use super::*;

    #[derive(Resource, Default)]
    struct Trace(Vec<u8>);

    fn first(mut trace: ResMut<Trace>) {
        trace.0.push(1);
    }

    fn second(mut trace: ResMut<Trace>) {
        trace.0.push(2);
    }

    fn fallible_first(mut trace: ResMut<Trace>) -> Result<(), &'static str> {
        trace.0.push(1);
        Ok(())
    }

    fn fallible_stop(mut trace: ResMut<Trace>) -> Result<(), &'static str> {
        trace.0.push(2);
        Err("deliberate failure")
    }

    fn fallible_write_transform(
        mut transforms: Query<&mut Transform2d>,
    ) -> Result<(), &'static str> {
        for _transform in &mut transforms {}
        Ok(())
    }

    fn write_transform(mut transforms: Query<&mut Transform2d>) {
        for _transform in &mut transforms {}
    }

    fn write_single_transform(_transform: Single<&mut Transform2d>) {}

    fn write_camera(mut cameras: Query<&mut ActiveCamera2d>) {
        for _camera in &mut cameras {}
    }

    fn write_single_camera(_camera: Single<&mut ActiveCamera2d>) {}

    fn fallible_write_camera(mut cameras: Query<&mut ActiveCamera2d>) -> Result<(), &'static str> {
        for _camera in &mut cameras {}
        Ok(())
    }

    fn read_camera(cameras: Query<&ActiveCamera2d>) {
        for _camera in &cameras {}
    }

    #[test]
    fn executes_in_registration_order() {
        let mut factories = StageFactories::default();
        factories.add(first);
        factories.add(second);

        let mut world = World::new();
        world.insert_resource(Trace::default());
        EventRegistry::default().install(&mut world, 1);
        let stage = factories.instantiate(&mut world, Stage::FixedUpdate);
        assert!(stage.is_ok());
        let mut stage = match stage {
            Ok(stage) => stage,
            Err(error) => panic!("unexpected setup error: {error}"),
        };

        assert!(stage.run(&mut world).is_ok());
        assert_eq!(world.resource::<Trace>().0, [1, 2]);
    }

    #[test]
    fn sequential_stage_reports_whether_it_contains_any_systems() {
        let empty = StageFactories::default();
        let mut world = World::new();
        let stage = empty
            .instantiate(&mut world, Stage::FixedUpdate)
            .expect("empty stage should instantiate");
        assert!(stage.is_empty());

        let mut populated = StageFactories::default();
        populated.add(first);
        let stage = populated
            .instantiate(&mut world, Stage::FixedUpdate)
            .expect("populated stage should instantiate");
        assert!(!stage.is_empty());
    }

    #[test]
    fn fallible_error_stops_later_systems_and_retains_diagnostics() {
        let mut factories = StageFactories::default();
        factories.add_fallible(fallible_first);
        factories.add_fallible(fallible_stop);
        factories.add(second);

        let mut world = World::new();
        world.insert_resource(Trace::default());
        let stage = factories.instantiate(&mut world, Stage::FixedUpdate);
        assert!(stage.is_ok());
        let mut stage = match stage {
            Ok(stage) => stage,
            Err(error) => panic!("unexpected setup error: {error}"),
        };

        let error = stage
            .run(&mut world)
            .expect_err("second System should fail");

        assert!(
            error.system().ends_with("fallible_stop"),
            "unexpected System name: {}",
            error.system()
        );
        assert_eq!(error.kind(), SystemFailureKind::ReturnedError);
        assert_eq!(error.location().index, 1);
        assert_eq!(error.reason(), "returned an error: deliberate failure");
        assert_eq!(world.resource::<Trace>().0, [1, 2]);
    }

    #[test]
    fn frame_system_transform_writes_are_rejected_at_setup() {
        let mut factories = StageFactories::default();
        factories.add(write_transform);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameTransformWrite { .. })
        ));
    }

    #[test]
    fn fallible_adapter_preserves_frame_transform_access() {
        let mut factories = StageFactories::default();
        factories.add_fallible(fallible_write_transform);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameTransformWrite { .. })
        ));
    }

    #[test]
    fn fixed_system_transform_writes_remain_supported() {
        let mut factories = StageFactories::default();
        factories.add(write_transform);
        let mut world = World::new();

        assert!(
            factories
                .instantiate(&mut world, Stage::FixedUpdate)
                .is_ok()
        );
    }

    #[test]
    fn frame_single_transform_writes_are_rejected_at_setup() {
        let mut factories = StageFactories::default();
        factories.add(write_single_transform);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameTransformWrite { .. })
        ));
    }

    #[test]
    fn fixed_single_transform_writes_remain_supported() {
        let mut factories = StageFactories::default();
        factories.add(write_single_transform);
        let mut world = World::new();

        assert!(
            factories
                .instantiate(&mut world, Stage::FixedUpdate)
                .is_ok()
        );
    }

    #[test]
    fn frame_system_camera_writes_are_rejected_at_setup() {
        let mut factories = StageFactories::default();
        factories.add(write_camera);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameCameraWrite { .. })
        ));
    }

    #[test]
    fn fixed_system_camera_writes_remain_supported() {
        let mut factories = StageFactories::default();
        factories.add(write_camera);
        let mut world = World::new();

        assert!(
            factories
                .instantiate(&mut world, Stage::FixedUpdate)
                .is_ok()
        );
    }

    #[test]
    fn frame_single_camera_writes_are_rejected_at_setup() {
        let mut factories = StageFactories::default();
        factories.add(write_single_camera);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameCameraWrite { .. })
        ));
    }

    #[test]
    fn fixed_single_camera_writes_remain_supported() {
        let mut factories = StageFactories::default();
        factories.add(write_single_camera);
        let mut world = World::new();

        assert!(
            factories
                .instantiate(&mut world, Stage::FixedUpdate)
                .is_ok()
        );
    }

    #[test]
    fn fallible_adapter_preserves_frame_camera_access() {
        let mut factories = StageFactories::default();
        factories.add_fallible(fallible_write_camera);
        let mut world = World::new();

        let result = factories.instantiate(&mut world, Stage::FrameUpdate);

        assert!(matches!(
            result,
            Err(SystemSetupError::FrameCameraWrite { .. })
        ));
    }

    #[test]
    fn frame_system_camera_reads_remain_supported() {
        let mut factories = StageFactories::default();
        factories.add(read_camera);
        let mut world = World::new();

        assert!(
            factories
                .instantiate(&mut world, Stage::FrameUpdate)
                .is_ok()
        );
    }
}
