use x32_core::{
    codec::{Message, Value},
    state::{Parameter, Setting, State, Target},
};
#[test]
fn monitor_mute_is_direct_and_unknown_is_rejected() {
    let mut state = State::default();
    assert!(
        state
            .prepare(&Target::Monitor, Parameter::Mute, Setting::Bool(true))
            .is_err()
    );
    assert!(state.observe(&Message {
        address: "/config/solo/mute".into(),
        values: vec![Value::Int(0)]
    }));
    assert_eq!(
        state
            .prepare(&Target::Monitor, Parameter::Mute, Setting::Bool(true))
            .expect("fixture")
            .values,
        vec![Value::Int(1)]
    );
    assert!(
        state
            .prepare(&Target::TalkA, Parameter::Mono, Setting::Bool(true))
            .is_err()
    );
    assert!(
        state
            .prepare(&Target::Monitor, Parameter::Level, Setting::Number(1.1))
            .is_err()
    );
}
