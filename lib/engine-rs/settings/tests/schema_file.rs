//! export/settings/schema.json, what the platforms read, is the table's export: `SETTINGS_RECORD=1 cargo test` writes it anew.

#[test]
fn schema_json_is_the_tables_export() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/export/settings/schema.json");
    let made = youmo_settings::schema_json();
    if std::env::var("SETTINGS_RECORD").as_deref() == Ok("1") {
        std::fs::write(path, &made).unwrap();
    }
    let stored = std::fs::read_to_string(path).unwrap_or_default();
    assert!(stored == made, "{path} is not the table's export: SETTINGS_RECORD=1 cargo test -p youmo-settings");
}

// HarmonyOS's backup carries what the schema says is carried there: the split's dock and the side area beside it
#[test]
fn the_dock_and_the_side_area_are_carried_on_harmony() {
    let carried: Vec<&str> = youmo_settings::schema()
        .into_iter()
        .filter(|d| d.carried() && d.platforms.contains(&youmo_settings::schema::OHOS))
        .map(|d| d.key)
        .collect();
    assert!(["split_dock", "wide_side", "board_styles"].iter().all(|k| carried.contains(k)), "{carried:?}");
}
