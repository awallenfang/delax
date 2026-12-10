
#[cfg(test)]
mod tests {
    use nice_plug::params::persist::PersistentField;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use crate::delay_engine::jump_builder::{Jump, JumpBuilder, Portal, SegmentEditor};
use crate::slint_ui::editor_state::{BufferEditorState, Validate};
use crate::slint_ui::frames::BufferChannel;

    fn version(state: &BufferEditorState, ch: BufferChannel) -> u64 {
        match ch {
            BufferChannel::Left => state.version_l.load(Ordering::Relaxed),
            BufferChannel::Right => state.version_r.load(Ordering::Relaxed),
        }
    }

    fn editor(state: &BufferEditorState, ch: BufferChannel) -> SegmentEditor {
        match ch {
            BufferChannel::Left => state.editor_l.lock().unwrap().clone(),
            BufferChannel::Right => state.editor_r.lock().unwrap().clone(),
        }
    }

    #[test]
    fn store_bumps_version_per_channel() {
        let state = BufferEditorState::default();
        let left = SegmentEditor::split_evenly(6, 3);
        let right = SegmentEditor::single(2);
        assert!(state.store_editor(BufferChannel::Left, left.clone()));
        assert!(state.store_editor(BufferChannel::Right, right.clone()));

        let ((jl, sl), (jr, sr)) = state.snapshot_jumps();
        assert_eq!(jl, left.build_jumps());
        assert_eq!(sl, 6);
        assert_eq!(jr, right.build_jumps());
        assert_eq!(sr, 2);
        assert_eq!(
            (
                version(&state, BufferChannel::Left),
                version(&state, BufferChannel::Right)
            ),
            (1, 1)
        );
    }

    #[test]
    fn store_keeps_portals_that_a_jump_round_trip_would_drop() {
        let state = BufferEditorState::default();
        let mut e = SegmentEditor::split_evenly(12, 3);
        e.unglue(1);
        e.move_exit(1, 1);
        assert!(state.store_editor(BufferChannel::Left, e.clone()));

        let stored = editor(&state, BufferChannel::Left);
        assert_eq!(stored.portals()[1], e.portals()[1]);
        assert!(stored.is_unglued(1), "the portal survives the store");
    }

    #[test]
    fn a_refused_gesture_bumps_no_version_and_changes_nothing() {
        let state = BufferEditorState::default();
        let mut e = SegmentEditor::split_evenly(12, 3);
        e.unglue(1);
        assert!(state.store_editor(BufferChannel::Left, e.clone()));
        let base = version(&state, BufferChannel::Left);
        let before = editor(&state, BufferChannel::Left);

        let mut probe = before.clone();
        for boundary in [0usize, 9, usize::MAX] {
            assert!(!probe.merge_segments(boundary), "merge({boundary})");
            assert!(!probe.unglue(boundary), "unglue({boundary})");
            assert!(!probe.reweld(boundary), "reweld({boundary})");
            assert!(!probe.move_boundary(boundary, 6), "move({boundary})");
        }
        assert!(!probe.move_exit(0, 6), "the wrap carries no portal");
        assert!(!probe.move_entry(9, 6));
        for (a, b) in [(0usize, 0usize), (1, 9), (9, 9), (usize::MAX, 0)] {
            assert!(!probe.can_swap(a, b), "can_swap({a}, {b})");
            assert!(!probe.swap_segments(a, b), "swap({a}, {b})");
        }
        assert_eq!(probe, before, "no refusal may mutate the editor");

        assert_eq!(version(&state, BufferChannel::Left), base);
        assert_eq!(editor(&state, BufferChannel::Left), before);
    }

    #[test]
    fn a_swap_reaches_the_published_segments_and_the_jump_table() {
        let state = BufferEditorState::default();
        let mut e = SegmentEditor::split_evenly(12, 4);
        assert!(state.store_editor(BufferChannel::Left, e.clone()));
        let base = version(&state, BufferChannel::Left);

        assert!(e.swap_segments(0, 2));
        assert!(state.store_editor(BufferChannel::Left, e.clone()));
        assert_eq!(version(&state, BufferChannel::Left), base + 1);

        let published = editor(&state, BufferChannel::Left);
        assert_eq!(published.order(), &[2, 1, 0, 3]);
        assert_eq!(
            published
                .segments()
                .iter()
                .map(|s| s.order)
                .collect::<Vec<_>>(),
            vec![2, 1, 0, 3],
            "the labels the UI renders come straight from this"
        );
        let d = state.derived_for(BufferChannel::Left).unwrap();
        assert_eq!(d.table, e.build_jumps(), "and so does the audio table");
    }

    #[test]
    fn a_buffer_length_change_rescales_the_layout_instead_of_replacing_it() {
        let state = BufferEditorState::default();
        let mut e = SegmentEditor::split_evenly(12, 3);
        e.swap_segments(0, 2);
        state.store_editor(BufferChannel::Left, e.clone());

        let grown = state.editor_for(BufferChannel::Left, 24);
        assert_eq!(grown.size(), 24);
        assert_eq!(
            grown.starts(),
            &[0, 8, 16],
            "the three segments must survive the resize, not be replaced"
        );
        assert_eq!(grown.order(), &[2, 1, 0], "and so must their order");

        let shrunk = state.editor_for(BufferChannel::Left, 2);
        assert_eq!(shrunk.size(), 2);
        assert!(shrunk.validate_cycle());
    }

    #[test]
    fn store_refuses_a_table_that_fails_validation() {
        let state = BufferEditorState::default();
        let before = editor(&state, BufferChannel::Left);
        let mut e = SegmentEditor::split_evenly(12, 4);
        e.swap_segments(0, 2);
        e.portals[1] = Some(Portal {
            exit: 11,
            entry: 11,
        });
        assert!(!e.validate_cycle(), "fixture must be invalid");
        assert!(!state.store_editor(BufferChannel::Left, e));
        assert_eq!(version(&state, BufferChannel::Left), 0);
        assert_eq!(editor(&state, BufferChannel::Left), before);
    }

    #[test]
    fn store_with_validate_never_skips_walk() {
        let state = BufferEditorState::default();

        let mut broken = SegmentEditor::split_evenly(12, 4);
        broken.swap_segments(0, 2);
        broken.portals[1] = Some(Portal {
            exit: 11,
            entry: 11,
        });
        assert!(!broken.validate_cycle());
        assert!(
            state.store_editor_with(BufferChannel::Left, broken.clone(), Validate::Never),
            "Validate::Never must not run the walk at all"
        );
        assert_eq!(editor(&state, BufferChannel::Left), broken);
        assert_eq!(version(&state, BufferChannel::Left), 1);

        // Which is why only covering-preserving edits may take that path.
        let mut resized = SegmentEditor::split_evenly(12, 3);
        resized.move_boundary(1, 5);
        assert!(
            resized.validate_cycle(),
            "a boundary move preserves covering by construction"
        );
        assert!(state.store_editor_with(BufferChannel::Right, resized, Validate::Never));
    }

    #[test]
    fn a_portal_move_leaves_the_rendered_segments_alone() {
        let mut e = SegmentEditor::split_evenly(12, 3);
        let before = e.segments();
        e.unglue(1);
        e.move_exit(1, 1);
        e.move_entry(1, 1);
        assert_eq!(
            e.segments(),
            before,
            "moving a portal knob must not move the segment rectangles"
        );
    }

    #[test]
    fn the_jump_table_round_trip_cannot_reconstruct_a_portal_layout() {
        let mut e = SegmentEditor::split_evenly(12, 3);
        e.unglue(1);
        e.move_entry(1, 1);

        let round_tripped = JumpBuilder::from_jumps(e.size(), &e.build_jumps()).segments();
        assert_ne!(
            round_tripped,
            e.segments(),
            "the round trip must be demonstrably wrong here, or this test is not testing anything"
        );

        let welded = SegmentEditor::split_evenly(12, 3);
        assert_eq!(
            JumpBuilder::from_jumps(welded.size(), &welded.build_jumps()).segments(),
            welded.segments()
        );
    }

    #[test]
    fn derived_cache_tracks_the_stored_version() {
        let state = BufferEditorState::default();
        assert!(
            state.derived_for(BufferChannel::Left).is_none(),
            "nothing derived yet, so the cache cannot be current"
        );
        let mut e = SegmentEditor::split_evenly(12, 3);
        e.unglue(1);
        e.move_exit(1, 1);
        state.store_editor(BufferChannel::Left, e.clone());

        let d = state.derived_for(BufferChannel::Left).expect("current");
        assert_eq!(d.version, version(&state, BufferChannel::Left));
        assert_eq!(d.table, e.build_jumps());
        assert_eq!(d.cycle, e.visit_cycle());
    }

    #[test]
    fn round_trips_welded_and_unglued_through_serde() {
        for portals in [false, true] {
            let mut e = SegmentEditor::split_evenly(12, 3);
            if portals {
                e.unglue(1);
                e.move_exit(1, 1);
            }
            let state = BufferEditorState::default();
            state.store_editor(BufferChannel::Left, e.clone());
            state.store_editor(BufferChannel::Right, e.clone());

            let json = serde_json::to_string(&state).unwrap();
            let back: BufferEditorState = serde_json::from_str(&json).unwrap();
            assert_eq!(
                editor(&back, BufferChannel::Left),
                e,
                "left, portals={portals}"
            );
            assert_eq!(
                editor(&back, BufferChannel::Right),
                e,
                "right, portals={portals}"
            );
        }
    }

    #[test]
    fn legacy_jump_shape_still_loads() {
        let json = r#"{"jumps_l":[{"from":2,"to":3,"rank":0},{"from":5,"to":0,"rank":1}],"size_l":6,"jumps_r":[],"size_r":0}"#;
        let back: BufferEditorState = serde_json::from_str(json).unwrap();
        let ((jl, sl), (jr, sr)) = back.snapshot_jumps();
        assert_eq!(jl, vec![Jump::new(2, 3, 0), Jump::new(5, 0, 1)]);
        assert_eq!(sl, 6);
        // size_r == 0 historically meant "unset" and resolved to an 8-way split.
        assert_eq!(jr, SegmentEditor::split_evenly(8, 8).build_jumps());
        assert_eq!(sr, 8);
    }

    #[test]
    fn persistent_field_copies_without_swapping_arc() {
        let state = Arc::new(BufferEditorState::default());
        state.store_editor(BufferChannel::Left, SegmentEditor::single(2));
        let fresh = BufferEditorState {
            version_l: Default::default(),
            version_r: Default::default(),
            editor_l: std::sync::Mutex::new(SegmentEditor::split_evenly(2, 2)),
            editor_r: std::sync::Mutex::new(SegmentEditor::split_evenly(2, 2)),
            derived_l: Default::default(),
            derived_r: Default::default(),
        };
        PersistentField::set(&state, fresh);
        assert_eq!(
            editor(&state, BufferChannel::Left),
            SegmentEditor::split_evenly(2, 2)
        );
        assert!(Arc::strong_count(&state) == 1);
    }

    #[test]
    fn persistent_field_bumps_versions_so_a_load_reaches_the_audio_thread() {
        let state = Arc::new(BufferEditorState::default());
        let before = version(&state, BufferChannel::Left);
        let fresh = BufferEditorState {
            version_l: Default::default(),
            version_r: Default::default(),
            editor_l: std::sync::Mutex::new(SegmentEditor::split_evenly(9, 3)),
            editor_r: std::sync::Mutex::new(SegmentEditor::split_evenly(9, 3)),
            derived_l: Default::default(),
            derived_r: Default::default(),
        };
        PersistentField::set(&state, fresh);
        assert!(
            version(&state, BufferChannel::Left) > before,
            "a load must change the version or the audio thread ignores it"
        );
        assert_eq!(editor(&state, BufferChannel::Left).size(), 9);
    }
}
