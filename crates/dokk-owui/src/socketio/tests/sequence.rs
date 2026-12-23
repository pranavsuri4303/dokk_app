//! Sequence tracker tests.

use super::*;

#[test]
fn tracker_skips_duplicates_and_flags_gaps() {
    let mut tracker = SequenceTracker::default();
    assert_eq!(
        tracker.observe("c", "m", Some(1)),
        SequenceObservation::Apply
    );
    assert_eq!(
        tracker.observe("c", "m", Some(2)),
        SequenceObservation::Apply
    );
    assert_eq!(
        tracker.observe("c", "m", Some(2)),
        SequenceObservation::Duplicate
    );
    assert_eq!(
        tracker.observe("c", "m", Some(1)),
        SequenceObservation::Duplicate
    );
    assert_eq!(
        tracker.observe("c", "m", Some(5)),
        SequenceObservation::Gap {
            last: Some(2),
            got: 5
        }
    );
    // After the gap the newer baseline is recorded.
    assert_eq!(
        tracker.observe("c", "m", Some(6)),
        SequenceObservation::Apply
    );
    // Streams are per message.
    assert_eq!(
        tracker.observe("c", "other", Some(1)),
        SequenceObservation::Apply
    );
    // First event already jumping ahead of 1 is a gap from baseline 0.
    assert_eq!(
        tracker.observe("c", "fresh", Some(3)),
        SequenceObservation::Gap { last: None, got: 3 }
    );
    assert_eq!(
        tracker.observe("c", "m", None),
        SequenceObservation::Unsequenced
    );
}

#[test]
fn tracker_finish_and_reset_clear_baseline() {
    let mut tracker = SequenceTracker::default();
    let _ = tracker.observe("c", "m", Some(4));
    tracker.finish("c", "m");
    assert_eq!(
        tracker.observe("c", "m", Some(1)),
        SequenceObservation::Apply
    );
    tracker.reset("c", "m");
    assert_eq!(
        tracker.observe("c", "m", Some(9)),
        SequenceObservation::Gap { last: None, got: 9 }
    );
    tracker.clear();
    assert_eq!(
        tracker.observe("c", "m", Some(1)),
        SequenceObservation::Apply
    );
}
