use x32_core::{
    codec::{self, Value},
    meters,
    state::{self, Parameter, Setting, State, Target},
};
#[test]
fn malformed_and_nonfinite_packets_rejected() {
    assert!(codec::decode(b"/x\0\0,f\0\0\x7f\x80\0\0").is_err());
    let packet = codec::encode(
        "/xinfo",
        &[
            Value::Int(3),
            Value::Text("X32".into()),
            Value::Blob(vec![1, 2, 3]),
        ],
    )
    .expect("fixture");
    for len in 0..packet.len() {
        assert!(codec::decode(&packet[..len]).is_err());
    }
    assert_eq!(codec::decode(&packet).expect("fixture").values.len(), 3);
}
#[test]
fn fader_curve_boundaries_and_inverses() {
    for (raw, db) in [
        (0.0, -90.0),
        (0.0625, -60.0),
        (0.25, -30.0),
        (0.5, -10.0),
        (0.75, 0.0),
        (1.0, 10.0),
    ] {
        assert!((state::fader_db(raw).expect("fixture") - db).abs() < 0.001);
        assert!((state::fader_raw(db).expect("fixture") - raw).abs() < 0.001);
    }
    assert!(state::fader_raw(f32::NAN).is_err());
    assert!(state::fader_raw(11.0).is_err());
}
#[test]
fn mute_groups_absolute_and_unknown_blocked() {
    let mut state = State::default();
    let target = Target::MuteGroup { index: 1 };
    assert!(
        state
            .prepare(&target, Parameter::Mute, Setting::Bool(true))
            .is_err()
    );
    for v in [0, 1] {
        let message = codec::Message {
            address: "/config/mute/1".into(),
            values: vec![Value::Int(v)],
        };
        assert!(state.observe(&message));
        let prepared = state
            .prepare(&target, Parameter::Mute, Setting::Bool(v == 0))
            .expect("fixture");
        assert_eq!(prepared.values, vec![Value::Int(1 - v)]);
    }
}
#[test]
fn rta_is_packed_i16_and_packet_length_exact() {
    let mut blob = 50u32.to_le_bytes().to_vec();
    for _ in 0..100 {
        blob.extend_from_slice(&(-256i16).to_le_bytes());
    }
    let samples = meters::decode_blob(15, &blob).expect("fixture");
    assert_eq!(samples, vec![-1.0; 100]);
    let packet = meters::packet(3, 1, 1, 3, &samples).expect("fixture");
    assert_eq!(packet.len(), 432);
    assert_eq!(&packet[..4], b"X32M");
    assert!(meters::decode_blob(16, &blob).is_err());
}

#[test]
fn output_aliases_keep_stereo_normalization_in_core() {
    let mut blob = 49u32.to_le_bytes().to_vec();
    for index in 0..49 {
        let value = match index {
            22 => 0.1f32,
            23 => 0.5,
            24 => 0.01,
            _ => 1.0,
        };
        blob.extend_from_slice(&value.to_le_bytes());
    }
    let blocks = meters::blocks(2, &blob, 1, 7).expect("fixture");
    let output = &blocks
        .iter()
        .find(|(kind, _)| *kind == 7)
        .expect("logical outputs")
        .1;
    let main = f32::from_le_bytes(
        output[32 + 22 * 4..32 + 23 * 4]
            .try_into()
            .expect("fixture"),
    );
    let mono = f32::from_le_bytes(
        output[32 + 23 * 4..32 + 24 * 4]
            .try_into()
            .expect("fixture"),
    );
    assert!((main - (-6.0206)).abs() < 0.001);
    assert!((mono - (-40.0)).abs() < 0.001);
    assert!(
        meters::bindings()
            .iter()
            .any(|binding| matches!(binding.target, Target::Main)
                && binding.block == 7
                && binding.index == 22)
    );
}
#[test]
fn iem_binary_projection_never_contains_other_bus_samples() {
    let levels: Vec<f32> = (0..24).map(|index| index as f32 - 50.0).collect();
    let reduction: Vec<f32> = (0..24).map(|index| index as f32).collect();
    let buffers = std::collections::BTreeMap::from([
        (
            7,
            x32_core::meters::packet(7, 12, 42, 1, &levels).expect("fixture"),
        ),
        (
            5,
            x32_core::meters::packet(5, 13, 42, 2, &reduction).expect("fixture"),
        ),
    ]);
    let result = x32_core::meters::iem_packets(2, &buffers).expect("projection");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].len(), 36);
    assert_eq!(result[1].len(), 36);
    assert_eq!(
        f32::from_le_bytes(result[0][32..36].try_into().expect("sample")),
        -49.0
    );
    assert_eq!(
        f32::from_le_bytes(result[1][32..36].try_into().expect("sample")),
        1.0
    );
    assert!(x32_core::meters::iem_packets(0, &buffers).is_err());
    assert!(
        x32_core::meters::iem_bindings(2)
            .iter()
            .all(|binding| matches!(
                binding.target,
                x32_core::state::Target::Bus { index: 2 }
                    | x32_core::state::Target::Send { bus: 2, .. }
            ))
    );
}
#[test]
fn missing_echo_expires_to_unknown_without_replaying_or_inventing_observation() {
    use x32_core::{
        codec::{Message, Value},
        safety::ApplyOutcome,
        state::{Parameter, Setting, State, Target},
    };
    let mut state = State::default();
    assert!(state.observe(&Message {
        address: "/ch/01/mix/on".into(),
        values: vec![Value::Int(1)]
    }));
    state
        .prepare(
            &Target::Channel { index: 1 },
            Parameter::Mute,
            Setting::Bool(true),
        )
        .expect("observed state");
    let changes =
        state.expire_pending(std::time::Instant::now() + std::time::Duration::from_secs(4));
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].observed, Some(Setting::Bool(false)));
    assert_eq!(changes[0].pending, None);
    assert_eq!(changes[0].outcome, ApplyOutcome::Unknown);
    assert!(
        state
            .expire_pending(std::time::Instant::now() + std::time::Duration::from_secs(5))
            .is_empty()
    );
}
