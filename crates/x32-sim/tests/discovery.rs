use std::time::Duration;
use x32_sim::{Faults, Simulator};

#[tokio::test]
async fn discovery_is_bounded_read_only_and_cancellable() -> Result<(), Box<dyn std::error::Error>>
{
    let sim = Simulator::start(Faults::default()).await?;
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    let found =
        x32_core::discovery::discover(sim.address, Duration::from_millis(100), receiver.clone())
            .await?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].endpoint, sim.address.to_string());
    assert_eq!(*sim.writes.borrow(), 0);
    cancel.send(true)?;
    assert!(
        x32_core::discovery::discover(sim.address, Duration::from_secs(1), receiver)
            .await?
            .is_empty()
    );
    assert_eq!(*sim.writes.borrow(), 0);
    sim.close();
    Ok(())
}
