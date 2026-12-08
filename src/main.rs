//! Dev only (`--features demo`): ALIAS as a standalone app that plays itself, for screenshots.
fn main() {
    nih_plug::nih_export_standalone::<alias::Alias>();
}
