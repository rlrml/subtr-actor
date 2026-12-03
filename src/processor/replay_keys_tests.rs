use super::*;

#[test]
fn cars_and_components_are_recognized_under_mode_specific_archetypes() {
    let kinds = [
        ("Archetypes.Car.Car_Default", CarActorKind::Car),
        (
            "Archetypes.KnockOut.GameEvent_Knockout:CarArchetype",
            CarActorKind::Car,
        ),
        (
            "Mutators.Mutators.Mutators.OnlineFreeplay:CarArchetype",
            CarActorKind::Car,
        ),
        (
            "Archetypes.CarComponents.CarComponent_Boost",
            CarActorKind::Boost,
        ),
        (
            "Archetypes.KnockOut.GameEvent_Knockout:CarArchetype.Dodge",
            CarActorKind::Dodge,
        ),
        ("Archetypes.Mutators.Mutator_Robin:Jump", CarActorKind::Jump),
        (
            "Archetypes.KnockOut.GameEvent_Knockout:CarArchetype.DoubleJump",
            CarActorKind::DoubleJump,
        ),
    ];
    for (name, kind) in kinds {
        assert_eq!(car_actor_kind(name), Some(kind), "{name}");
    }
}

#[test]
fn untracked_components_and_other_actors_are_not_car_actors() {
    for name in [
        "Archetypes.CarComponents.CarComponent_FlipCar",
        "Archetypes.KnockOut.GameEvent_Knockout:CarArchetype.Torque",
        "Archetypes.Mutators.Mutator_Robin:AutoFlip",
        "Archetypes.GameEvent.GameEvent_Season",
        "Archetypes.Ball.Ball_Default",
    ] {
        assert_eq!(car_actor_kind(name), None, "{name}");
    }
}

#[test]
fn game_info_class_is_the_last_segment_of_its_archetype() {
    assert_eq!(
        game_info_class_name(
            "GameInfo_KnockOut.KnockOut.GameInfo_KnockOut:GameReplicationInfoArchetype"
        ),
        Some("GameInfo_KnockOut")
    );
    assert_eq!(
        game_info_class_name("GameInfo_Soccar.GameInfo.GameInfo_Soccar:Archetype"),
        None
    );
}

#[test]
fn props_spawned_beside_the_ball_are_auxiliary() {
    for name in [
        "Archetypes.Ball.Ball_Trajectory",
        "Archetypes.Ball.Ball_Fire_Obstacle",
        "Archetypes.Ball.Ball_RingSpawner",
        "Archetypes.Ball.BallComponent_KeepUp",
    ] {
        assert!(is_auxiliary_ball_type_object_name(name), "{name}");
    }
    for name in ["Archetypes.Ball.Ball_Default", "Archetypes.Ball.CubeBall"] {
        assert!(!is_auxiliary_ball_type_object_name(name), "{name}");
    }
}
