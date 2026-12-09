use std::time::Duration;
use x32_core::{
    codec::{self, Value},
    session::{Session, Write},
    state::{Parameter, Setting, Target},
};
use x32_sim::{Faults, Simulator};
#[tokio::test]
async fn startup_reads_only_and_rejects_stale_session() -> Result<(), Box<dyn std::error::Error>> {
    let sim = Simulator::start(Faults {
        drop_every: 11,
        duplicate_every: 7,
        reorder: true,
    })
    .await?;
    let session = Session::connect(sim.address).await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(12), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().controls.iter().any(|c| {
                c.target == Target::Channel { index: 32 }
                    && c.parameter == Parameter::Fader
                    && c.observed.is_some()
            }) {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert_eq!(*sim.writes.borrow(), 0);
    assert!(
        session
            .write(Write {
                session_id: "stale".into(),
                target: Target::Channel { index: 32 },
                parameter: Parameter::Fader,
                value: Setting::Number(0.0)
            })
            .await
            .is_err()
    );
    let id = snapshots.borrow().session_id.clone();
    session
        .write(Write {
            session_id: id,
            target: Target::Channel { index: 32 },
            parameter: Parameter::Fader,
            value: Setting::Number(0.0),
        })
        .await?;
    session.close();
    sim.close();
    Ok(())
}
#[tokio::test]
async fn probe_query_is_read_only() -> Result<(), Box<dyn std::error::Error>> {
    let sim = Simulator::start(Faults::default()).await?;
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await?;
    socket
        .send_to(&codec::encode("/xinfo", &[])?, sim.address)
        .await?;
    let mut bytes = [0u8; 1024];
    let (len, _) =
        tokio::time::timeout(Duration::from_secs(1), socket.recv_from(&mut bytes)).await??;
    assert!(matches!(
        codec::decode(&bytes[..len])?.values.first(),
        Some(Value::Text(_))
    ));
    assert_eq!(*sim.writes.borrow(), 0);
    sim.close();
    Ok(())
}

#[tokio::test]
async fn loss_invalidates_session_without_replay() -> Result<(), Box<dyn std::error::Error>> {
    let sim = Simulator::start(Faults::default()).await?;
    let session = Session::connect(sim.address).await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().connected {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    let old = snapshots.borrow().session_id.clone();
    sim.close();
    tokio::time::timeout(Duration::from_secs(7), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().session_id != old {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert!(!snapshots.borrow().connected);
    assert!(
        snapshots
            .borrow()
            .controls
            .iter()
            .all(|c| c.observed.is_none() && c.pending.is_none())
    );
    assert!(
        session
            .write(Write {
                session_id: old,
                target: Target::Channel { index: 1 },
                parameter: Parameter::Fader,
                value: Setting::Number(0.0)
            })
            .await
            .is_err()
    );
    session.close();
    Ok(())
}

#[tokio::test]
async fn selected_processing_reads_without_defaults_and_rejects_old_target()
-> Result<(), Box<dyn std::error::Error>> {
    let sim = Simulator::start(Faults::default()).await?;
    let session = Session::connect_demo(sim.address).await?;
    let id = session.snapshots.borrow().session_id.clone();
    session
        .read_details(id.clone(), Target::Channel { index: 1 })
        .await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().details.as_ref().is_some_and(|view| {
                view.properties
                    .iter()
                    .all(|property| property.observed.is_some())
            }) {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert_eq!(*sim.writes.borrow(), 0);
    let write = x32_core::details::DetailWrite {
        session_id: id.clone(),
        target: Target::Channel { index: 1 },
        key: "gate.thr".into(),
        value: Setting::Number(0.7),
        physical: false,
    };
    let values = std::collections::BTreeMap::from([
        ("gate.thr".to_owned(), Setting::Number(0.7)),
        ("config.name".into(), Setting::Text("Voz preset".into())),
        ("config.color".into(), Setting::Number(4.0)),
    ]);
    let request = x32_core::presets::ApplyPreset {
        session_id: id.clone(),
        target: Target::Channel { index: 1 },
        confirmed: false,
        values,
    };
    assert!(session.apply_preset(request.clone()).await.is_err());
    let mut invalid = request.clone();
    invalid.confirmed = true;
    invalid
        .values
        .insert("preamp.phantom".into(), Setting::Bool(true));
    assert!(session.apply_preset(invalid).await.is_err());
    assert_eq!(*sim.writes.borrow(), 0);
    let result = session
        .apply_preset(x32_core::presets::ApplyPreset {
            confirmed: true,
            ..request
        })
        .await?;
    assert_eq!(result.sent, 3);
    assert_eq!(result.outcome, x32_core::safety::ApplyOutcome::Pending);
    session.write_detail(write.clone()).await?;
    session
        .read_details(id, Target::Channel { index: 2 })
        .await?;
    assert!(session.write_detail(write).await.is_err());
    session.close();
    sim.close();
    Ok(())
}

#[tokio::test]
async fn unknown_mixer_model_remains_read_only() -> Result<(), Box<dyn std::error::Error>> {
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await?;
    let endpoint = socket.local_addr()?;
    let server = tokio::spawn(async move {
        let mut domain = x32_core::emulator::Emulator::default();
        let mut bytes = [0u8; 65536];
        loop {
            let Ok((len, peer)) = socket.recv_from(&mut bytes).await else {
                break;
            };
            let Ok(query) = codec::decode(&bytes[..len]) else {
                continue;
            };
            if let Some(mut reply) = domain.reply(&query) {
                assert!(!reply.wrote);
                if query.address == "/xinfo" {
                    reply.message.values[2] = Value::Text("UNKNOWN".into());
                }
                if let Ok(bytes) = codec::encode(&reply.message.address, &reply.message.values) {
                    let _ = socket.send_to(&bytes, peer).await;
                }
            }
        }
    });
    let session = Session::connect(endpoint).await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().identity.is_some()
                && snapshots.borrow().controls.iter().any(|c| {
                    c.target == Target::Channel { index: 1 }
                        && c.parameter == Parameter::Fader
                        && c.observed.is_some()
                })
            {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert!(!snapshots.borrow().write_supported);
    let id = snapshots.borrow().session_id.clone();
    assert!(
        session
            .write(Write {
                session_id: id,
                target: Target::Channel { index: 1 },
                parameter: Parameter::Fader,
                value: Setting::Number(0.0)
            })
            .await
            .is_err()
    );
    session.close();
    server.abort();
    Ok(())
}

#[tokio::test]
async fn discrete_mute_transitions_are_ordered_not_coalesced()
-> Result<(), Box<dyn std::error::Error>> {
    let sim = Simulator::start(Faults::default()).await?;
    let session = Session::connect_demo(sim.address).await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().write_supported
                && snapshots.borrow().controls.iter().any(|c| {
                    c.target == Target::Channel { index: 1 }
                        && c.parameter == Parameter::Mute
                        && c.observed.is_some()
                })
            {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    let initial = snapshots.borrow().clone();
    let cursor = initial.discrete_cursor;
    let id = initial.session_id;
    for muted in [true, false] {
        session
            .write(Write {
                session_id: id.clone(),
                target: Target::Channel { index: 1 },
                parameter: Parameter::Mute,
                value: Setting::Bool(muted),
            })
            .await?;
    }
    let changes = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let batch = session.state_since(&id, &cursor)?;
            let values: Vec<bool> = batch
                .batch
                .events
                .iter()
                .filter_map(|event| match &event.change {
                    x32_core::events::Change::Control { control }
                        if control.target == Target::Channel { index: 1 }
                            && control.parameter == Parameter::Mute =>
                    {
                        match control.observed {
                            Some(Setting::Bool(value)) => Some(value),
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .collect();
            if values.len() >= 2 {
                return Ok::<_, x32_core::state::Error>(values);
            }
            snapshots
                .changed()
                .await
                .map_err(|_| x32_core::state::Error::Queue)?;
        }
    })
    .await??;
    assert_eq!(&changes[..2], &[true, false]);
    session.close();
    sim.close();
    Ok(())
}

#[tokio::test]
async fn rta_subscription_expires_without_client_replay() -> Result<(), Box<dyn std::error::Error>>
{
    let sim = Simulator::start(Faults::default()).await?;
    let session = Session::connect_demo(sim.address).await?;
    let mut snapshots = session.snapshots.clone();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            snapshots.changed().await?;
            if snapshots.borrow().write_supported {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    let id = snapshots.borrow().session_id.clone();
    let mut meters = session.meters.clone();
    assert!(!meters.borrow().contains_key(&6));
    session.set_rta(&id, true)?;
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            meters.changed().await?;
            if meters.borrow().contains_key(&6) {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert_eq!(*sim.writes.borrow(), 0);
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            meters.changed().await?;
            if !meters.borrow().contains_key(&6) {
                break;
            }
        }
        Ok::<_, tokio::sync::watch::error::RecvError>(())
    })
    .await??;
    assert_eq!(*sim.writes.borrow(), 0);
    session.close();
    sim.close();
    Ok(())
}
