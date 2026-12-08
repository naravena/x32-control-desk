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
