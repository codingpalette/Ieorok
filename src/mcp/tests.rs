use super::*;
use crate::draft::Draft;
use crate::script::Cue;

#[test]
fn scene_tokens_are_pinned_to_original_time_and_session() {
    let mut a = Scenes::default();
    let b = Scenes::default();
    let token = a.issue(9123);
    a.issue(12_000);
    assert_eq!(a.lookup(&token).unwrap(), 9123);
    assert!(b.lookup(&token).is_err());
    a.consume(&token);
    assert!(a.lookup(&token).is_err());
}

#[test]
fn suggestions_are_reviewable_single_lines() {
    assert_eq!(
        clean_lines(vec![" 하나\n둘 ".into(), "하나 둘".into()]).unwrap(),
        ["하나 둘"]
    );
    for invalid in [
        vec![],
        vec![" ".into()],
        vec!["a".repeat(501)],
        vec!["hi".into(); 6],
    ] {
        assert!(clean_lines(invalid).is_err());
    }
}
fn line(ms: u64) -> Cue {
    Cue {
        ms,
        text: "대사".into(),
    }
}
#[test]
fn drafts_preserve_review_state_and_reject_overlaps_as_a_batch() {
    let d = Draft::default();
    let old = [line(1000)];
    let mut d = stage(&d, 30, vec![line(61000), line(31000)], &old, 120000).unwrap();
    d.toggle(31000);
    let added = stage(&d, 30, vec![line(91000)], &old, 120000).unwrap();
    assert!(!added.selected(31000));
    assert_eq!(added.rows.len(), 3);
    assert_eq!(d.rows, [line(31000), line(61000)]);
    for bad in [
        vec![],
        vec![line(0)],
        vec![line(41000)],
        vec![line(120000)],
        vec![line(92000), line(96000)],
    ] {
        assert!(stage(&d, 30, bad, &old, 120000).is_err());
    }
    for step in [0, 29, 60] {
        assert!(stage(&d, step, vec![line(92000)], &old, 120000).is_err())
    }
}

#[test]
fn only_time_and_video_id_can_be_provided_for_capture() {
    assert!(serde_json::from_str::<Scene>(r#"{"video_id":"a","path":"/tmp/arbitrary"}"#).is_err());
    assert!(serde_json::from_str::<Scene>(r#"{"video_id":"a","ms":-1}"#).is_err());
    assert!(serde_json::from_str::<Scene>(r#"{"video_id":"a"}"#).is_ok());
}
