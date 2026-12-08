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
