use x32_core::{
    codec::{Message, Value},
    state::{Parameter, Setting, State, Target},
};
#[test]
fn send_values_are_absolute_and_do_not_modify_main() {
    let mut state = State::default();
    let target = Target::Send { index: 32, bus: 16 };
    assert!(
        state
            .prepare(&target, Parameter::Fader, Setting::Number(0.0))
            .is_err()
    );
    assert!(state.observe(&Message {
        address: "/ch/32/mix/16/level".into(),
        values: vec![Value::Float(0.5)]
    }));
    let command = state
        .prepare(&target, Parameter::Fader, Setting::Number(0.0))
        .expect("fixture");
    assert_eq!(command.address, "/ch/32/mix/16/level");
    assert_eq!(command.values, vec![Value::Float(0.75)]);
    assert!(
        state
            .prepare(
                &Target::Send { index: 32, bus: 17 },
                Parameter::Fader,
                Setting::Number(0.0)
            )
            .is_err()
    );
    assert!(
        state
            .controls
            .iter()
            .filter(|c| matches!(c.target, Target::Main))
            .all(|c| c.observed.is_none() && c.pending.is_none())
    );
}
