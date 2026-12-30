//! No-payload World replacement helpers and deterministic arbitration.

use bevy_ecs::prelude::{Res, Resource};

use crate::{
    commands::{CommandEnqueueError, LogicCommands},
    identity::{TransitionIntentToken, WorldFactoryId},
    input::{Action, FixedInput},
};

/// One World-owned route from a fixed input press to World replacement.
///
/// The descriptor is inert until
/// [`crate::app::Application::add_world_replacement_on_press_system`] is
/// registered. That adapter observes every matching press occurrence in
/// FixedUpdate and forwards the occurrence's runtime-issued causal token to
/// the ordinary deferred World-replacement command path. Physical key binding
/// remains separate application configuration.
///
/// A route belongs only to the World containing this Resource and disappears
/// when that World is replaced. Applications needing conditional navigation,
/// multiple destinations, payloads, or FrameUpdate timing should use an
/// ordinary System instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Resource)]
pub struct WorldReplacementOnPress<A: Action> {
    action: A,
    target: WorldFactoryId,
}

impl<A: Action> WorldReplacementOnPress<A> {
    /// Creates one infallible action-to-factory route.
    ///
    /// Factory provenance is checked by the existing transition runtime only
    /// when a matching press requests replacement. Replace the complete Copy
    /// Resource through `ResMut` when an earlier System must change both route
    /// fields atomically.
    pub const fn new(action: A, target: WorldFactoryId) -> Self {
        Self { action, target }
    }

    /// Returns the logical action whose press occurrences request replacement.
    pub const fn action(&self) -> A {
        self.action
    }

    /// Returns the opaque registered World factory selected by this route.
    pub const fn target(&self) -> WorldFactoryId {
        self.target
    }
}

pub(crate) fn replace_world_on_press<A: Action>(
    input: FixedInput<A>,
    route: Option<Res<WorldReplacementOnPress<A>>>,
    mut commands: LogicCommands,
) -> Result<(), CommandEnqueueError> {
    let Some(route) = route else {
        return Ok(());
    };
    for edge in input.pressed(route.action) {
        commands.replace_world(edge.intent(), route.target)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransitionRequest {
    intent: TransitionIntentToken,
    target: WorldFactoryId,
}

impl TransitionRequest {
    pub(crate) const fn new(intent: TransitionIntentToken, target: WorldFactoryId) -> Self {
        Self { intent, target }
    }

    pub(crate) const fn intent(self) -> TransitionIntentToken {
        self.intent
    }

    pub(crate) const fn target(self) -> WorldFactoryId {
        self.target
    }
}

/// Diagnostic emitted when independent causes converge on the same World.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConvergentTransitionWarning {
    distinct_intents: usize,
}

impl ConvergentTransitionWarning {
    /// Returns the number of distinct causal tokens that requested the target.
    pub const fn distinct_intents(self) -> usize {
        self.distinct_intents
    }
}

/// Reason an otherwise well-formed transition batch did not select a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionRejection {
    /// One causal token was reused for different targets.
    MalformedIntent,
    /// Independent causal tokens selected different targets.
    Conflict,
    /// The runner could not reserve space to compare all submitted intents.
    AllocationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransitionArbitration {
    None,
    Replace {
        target: WorldFactoryId,
        warning: Option<ConvergentTransitionWarning>,
    },
    Rejected(TransitionRejection),
}

/// Storage belongs to the runner and survives both commits and rejections.
/// Only the number of distinct causes matters. Table iteration order is never
/// observable. A lone request needs no hashing or allocation.
#[derive(Default)]
pub(crate) struct TransitionScratch {
    targets: std::collections::HashMap<TransitionIntentToken, WorldFactoryId>,
}

impl TransitionScratch {
    pub(crate) fn arbitrate(&mut self, requests: &[TransitionRequest]) -> TransitionArbitration {
        let Some(first) = requests.first() else {
            return TransitionArbitration::None;
        };
        if requests.len() == 1 {
            return TransitionArbitration::Replace {
                target: first.target,
                warning: None,
            };
        }
        self.targets.clear();
        if self.targets.try_reserve(requests.len()).is_err() {
            return TransitionArbitration::Rejected(TransitionRejection::AllocationFailed);
        }
        let mut conflict = false;
        for request in requests {
            // Even after a conflict, a malformed token takes precedence.
            conflict |= request.target != first.target;
            if let Some(old) = self.targets.insert(request.intent, request.target)
                && old != request.target
            {
                return TransitionArbitration::Rejected(TransitionRejection::MalformedIntent);
            }
        }
        if conflict {
            return TransitionArbitration::Rejected(TransitionRejection::Conflict);
        }
        let distinct_intents = self.targets.len();
        TransitionArbitration::Replace {
            target: first.target,
            warning: (distinct_intents > 1)
                .then_some(ConvergentTransitionWarning { distinct_intents }),
        }
    }
}

/// Most recent completed replacement attempt, available through
/// `Res<LastTransition>` in both desktop and headless applications. Empty in
/// isolated Startup. An ordinary frame without an attempt preserves the value.
/// Exit-suppressed requests and discarded command batches are not attempts.
#[derive(Resource, Debug)]
pub struct LastTransition(Option<TransitionRecord>);

impl LastTransition {
    pub(crate) const fn empty() -> Self {
        Self(None)
    }

    /// Reads the last result. Use the accepted frame index to handle it once.
    pub fn latest(&self) -> Option<&TransitionRecord> {
        self.0.as_ref()
    }

    pub(crate) fn completed(
        frame_index: u64,
        source: crate::identity::WorldGeneration,
        result: &crate::headless::FrameTransition,
    ) -> Option<Self> {
        use crate::headless::FrameTransition;
        let (target, outcome) = match result {
            FrameTransition::None => return None,
            FrameTransition::Invalid(reason) => (None, TransitionStatus::Invalid(*reason)),
            FrameTransition::Rejected(reason) => (None, TransitionStatus::Rejected(*reason)),
            FrameTransition::PreparationFailed { target, error } => (
                Some(*target),
                TransitionStatus::PreparationFailed(error.to_string()),
            ),
            FrameTransition::Committed { target, new, .. } => {
                (Some(*target), TransitionStatus::Committed(*new))
            }
        };
        Some(Self(Some(TransitionRecord {
            frame_index,
            source,
            target,
            outcome,
        })))
    }
}

/// Diagnostic for one completed transition. Stored only until the next attempt.
#[derive(Debug)]
pub struct TransitionRecord {
    /// Accepted application frame index, starting at zero.
    pub frame_index: u64,
    /// World whose systems issued the requests.
    pub source: crate::identity::WorldGeneration,
    /// Selected factory, absent when validation or arbitration rejected the batch.
    pub target: Option<WorldFactoryId>,
    /// Result visible to the next update, including in a replacement World.
    pub outcome: TransitionStatus,
}

/// Compact result for systems that do not receive the host's frame report.
#[derive(Debug, PartialEq, Eq)]
pub enum TransitionStatus {
    /// Validation failed before a target could be selected.
    Invalid(crate::headless::TransitionRequestFailure),
    /// The requests could not be resolved to a single target.
    Rejected(TransitionRejection),
    /// The selected candidate was discarded. Contains the diagnostic message.
    PreparationFailed(String),
    /// The new World was installed with this generation.
    Committed(crate::identity::WorldGeneration),
}

#[cfg(test)]
mod tests {
    use crate::identity::{ApplicationId, WorldGeneration};

    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum TestAction {
        Continue,
    }

    fn factory(application: ApplicationId, slot: u32) -> WorldFactoryId {
        WorldFactoryId::new(application, slot, 1)
    }

    fn intent(application: ApplicationId, occurrence: u64) -> TransitionIntentToken {
        TransitionIntentToken::direct(
            application,
            WorldGeneration::new(application, 1),
            9,
            occurrence,
        )
    }

    #[test]
    fn arbitration_preserves_priority_and_counts_across_reused_batches() {
        let app = ApplicationId::from_raw(1);
        let mut scratch = TransitionScratch::default();
        // Three tokens and two targets, all sequences of length 0 through 6.
        for length in 0..=6 {
            for mut code in 0..6_usize.pow(length) {
                let requests: Vec<_> = (0..length)
                    .map(|_| {
                        let symbol = code % 6;
                        code /= 6;
                        TransitionRequest::new(
                            intent(app, (symbol / 2) as u64),
                            factory(app, (symbol % 2) as u32),
                        )
                    })
                    .collect();
                let expected = if let Some(first) = requests.first() {
                    if requests.iter().any(|a| {
                        requests
                            .iter()
                            .any(|b| a.intent == b.intent && a.target != b.target)
                    }) {
                        TransitionArbitration::Rejected(TransitionRejection::MalformedIntent)
                    } else if requests.iter().any(|r| r.target != first.target) {
                        TransitionArbitration::Rejected(TransitionRejection::Conflict)
                    } else {
                        let distinct_intents = (0..3)
                            .filter(|i| requests.iter().any(|r| r.intent == intent(app, *i)))
                            .count();
                        TransitionArbitration::Replace {
                            target: first.target,
                            warning: (distinct_intents > 1)
                                .then_some(ConvergentTransitionWarning { distinct_intents }),
                        }
                    }
                } else {
                    TransitionArbitration::None
                };
                assert_eq!(scratch.arbitrate(&requests), expected, "{requests:?}");
            }
        }
    }

    #[test]
    fn replacement_on_press_preserves_its_action_and_opaque_target() {
        let application = ApplicationId::from_raw(1);
        let target = factory(application, 3);
        let route = WorldReplacementOnPress::new(TestAction::Continue, target);

        assert_eq!(route.action(), TestAction::Continue);
        assert_eq!(route.target(), target);
        assert_eq!(route, route);
        let copied = route;
        assert_eq!(copied, route);
    }

    #[test]
    fn same_intent_and_target_coalesce() {
        let application = ApplicationId::from_raw(1);
        let target = factory(application, 0);
        let intent = intent(application, 1);
        let requests = [
            TransitionRequest::new(intent, target),
            TransitionRequest::new(intent, target),
        ];

        assert_eq!(
            TransitionScratch::default().arbitrate(&requests),
            TransitionArbitration::Replace {
                target,
                warning: None,
            }
        );
    }

    #[test]
    fn same_intent_with_different_targets_is_malformed() {
        let application = ApplicationId::from_raw(1);
        let intent = intent(application, 1);
        let requests = [
            TransitionRequest::new(intent, factory(application, 0)),
            TransitionRequest::new(intent, factory(application, 1)),
        ];

        assert_eq!(
            TransitionScratch::default().arbitrate(&requests),
            TransitionArbitration::Rejected(TransitionRejection::MalformedIntent)
        );
    }

    #[test]
    fn different_intents_with_same_target_converge() {
        let application = ApplicationId::from_raw(1);
        let target = factory(application, 0);
        let requests = [
            TransitionRequest::new(intent(application, 1), target),
            TransitionRequest::new(intent(application, 2), target),
        ];

        assert_eq!(
            TransitionScratch::default().arbitrate(&requests),
            TransitionArbitration::Replace {
                target,
                warning: Some(ConvergentTransitionWarning {
                    distinct_intents: 2,
                }),
            }
        );
    }

    #[test]
    fn different_intents_with_different_targets_conflict() {
        let application = ApplicationId::from_raw(1);
        let requests = [
            TransitionRequest::new(intent(application, 1), factory(application, 0)),
            TransitionRequest::new(intent(application, 2), factory(application, 1)),
        ];

        assert_eq!(
            TransitionScratch::default().arbitrate(&requests),
            TransitionArbitration::Rejected(TransitionRejection::Conflict)
        );
    }
}
