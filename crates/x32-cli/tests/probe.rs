#[tokio::test]
async fn cli_probe_against_simulator() -> Result<(), Box<dyn std::error::Error>> {
    let sim = x32_sim::Simulator::start(x32_sim::Faults::default()).await?;
    let endpoint = sim.address.to_string();
    let output = tokio::task::spawn_blocking(move || {
        std::process::Command::new(env!("CARGO_BIN_EXE_x32-cli"))
            .args(["--probe", &endpoint])
            .output()
    })
    .await??;
    assert!(output.status.success());
    assert_eq!(*sim.writes.borrow(), 0);
    sim.close();
    Ok(())
}
