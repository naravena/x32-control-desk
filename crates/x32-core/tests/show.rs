use x32_core::show::parse_showdump_node;
#[test]
fn show_metadata_never_implies_active_scene() {
    let (_, scenes) = parse_showdump_node(
        "/-show/showfile/scene/000 \"DEMO \\\"voz\\\"\" \"nota\"\n/-show/showfile/scene/100 \"fuera\" \"rango\"\n/-show/showfile/scene/001 \"sin cierre",
    );
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0].index, 0);
    assert_eq!(scenes[0].name, "DEMO \"voz\"");
}
