use x32_core::{presets, state::Setting};
#[test]
fn legacy_rows_remain_lossless_and_generations_never_overwrite()
-> Result<(), Box<dyn std::error::Error>> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|error| std::io::Error::other(error.to_string()))?;
    let directory =
        std::env::temp_dir().join(format!("x32-presets-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory)?;
    let mut row = vec!["0".to_owned(); 24];
    row[0] = "Voz".into();
    let text = format!("{}\n{}\ncorrupta\tNaN", row.join("\t"), row.join("\t"));
    let source = directory.join("original.tsv");
    std::fs::write(&source, &text)?;
    let mut file = presets::from_tsv(&text)?;
    assert_eq!(file.legacy_rows.len(), 3);
    assert_eq!(file.presets.len(), 2);
    assert!(file.presets.contains_key("Voz (2)"));
    assert!(!file.presets["Voz"].contains_key("eq.1.on"));
    assert_eq!(file.legacy_rows[0].len(), 24);
    let first = presets::save_generation(&directory, &file)?;
    let before = std::fs::read(&first)?;
    file.presets
        .get_mut("Voz")
        .ok_or("fixture")?
        .insert("preamp.hpf".into(), Setting::Number(0.5));
    let second = presets::save_generation(&directory, &file)?;
    assert_eq!(std::fs::read(&first)?, before);
    assert_eq!(std::fs::read_to_string(&source)?, text);
    assert!(matches!(
        presets::load_latest(&directory)?.presets["Voz"]["preamp.hpf"],
        Setting::Number(0.5)
    ));
    std::fs::remove_file(first)?;
    std::fs::remove_file(second)?;
    std::fs::remove_file(source)?;
    std::fs::remove_dir(directory)?;
    Ok(())
}
