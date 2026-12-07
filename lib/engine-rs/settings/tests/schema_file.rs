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
