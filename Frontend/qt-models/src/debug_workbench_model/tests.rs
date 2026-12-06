use super::build_footer_help;

#[test]
fn footer_help_reflects_cpu_sub_pane_and_units_bit_toggle() {
    assert!(build_footer_help(1, "cpu", false, false, 0, true).contains("Toggle BP"));
    assert!(build_footer_help(1, "cpu", false, false, 1, true).contains("Edit Reg"));
    assert!(build_footer_help(1, "cpu", false, false, 1, false).contains("Inspect Reg"));
    assert!(build_footer_help(1, "units", false, false, 0, false).contains("Toggle Bit"));
}
