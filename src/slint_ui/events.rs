pub enum UiEvent {
    ParamChanged {
        id: String,
        value: f32,
    },
    SetDiv {
        div_id: String,
        bpm_id: String,
        factor: f32,
    },
    SetTimeMode {
        bpm_id: String,
    },
    SetEffectOrder {
        order: Vec<String>,
    },
    SetSegmentSwap {
        channel: i32,
        first_id: i32,
        second_id: i32,
    },
    MoveSegmentBoundary {
        channel: i32,
        boundary: i32,
        pos: f32,
    },
    UngluePortal {
        channel: i32,
        boundary: i32,
    },
    MovePortalExit {
        channel: i32,
        boundary: i32,
        pos: f32,
    },
    MovePortalEntry {
        channel: i32,
        boundary: i32,
        pos: f32,
    },
    ReweldPortal {
        channel: i32,
        boundary: i32,
    },
    PresetSplit {
        channel: i32,
        splits: i32,
    },
    SplitSegment {
        channel: i32,
        segment: i32,
    },
    MergeSegments {
        channel: i32,
        boundary: i32,
    },
}
