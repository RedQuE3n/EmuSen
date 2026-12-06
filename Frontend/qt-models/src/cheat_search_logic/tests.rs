use super::*;

fn sample_state() -> CheatSearchState {
    let mut s = CheatSearchState::default();
    s.set_spaces(vec![
        SpaceOption { name: "ROM".into(), size: 524288, writable: false, side_effects: false, byte_order: "little".into() },
        SpaceOption { name: "WRAM".into(), size: 131072, writable: true, side_effects: false, byte_order: "little".into() },
    ]);
    s
}

#[test]
fn context_gating_locks_float_width_and_initial_ops() {
    let mut s = sample_state();
    assert_eq!(s.space, "WRAM");
    assert!(s.op_allowed("unknown"));
    assert!(!s.op_allowed("changed"));
    s.set_sign("float");
    assert_eq!(s.width, 4);
    assert_eq!(s.base, "dec");
    s.set_width(2);
    assert_eq!(s.sign, "unsigned");
    s.has_search = true;
    assert!(!s.op_allowed("unknown"));
    assert!(s.op_allowed("changed"));
}

#[test]
fn builds_initial_and_next_scan_commands() {
    let mut s = sample_state();
    assert_eq!(
        build_search_command(&s).unwrap(),
        "search unknown WRAM -w 2 --unsigned --le --dec --aligned --json"
    );
    s.op = "between".into();
    s.value_text = "10".into();
    s.hi_text = "99".into();
    assert_eq!(
        build_search_command(&s).unwrap(),
        "search between WRAM 10 99 -w 2 --unsigned --le --dec --aligned --json"
    );
    s.has_search = true;
    s.op = "decby".into();
    s.value_text = "5".into();
    assert_eq!(build_search_command(&s).unwrap(), "search decby 5 --unsigned --le --dec --json");
    assert_eq!(build_list_command(&s), "search list 200 --dec --json");
}

#[test]
fn builds_aob_pointer_write_freeze_and_cheat_commands() {
    let mut s = sample_state();
    s.set_mode("aob");
    s.aob_text = "00 FF ?? 12".into();
    assert_eq!(build_search_command(&s).unwrap(), "memfind WRAM 00FF??12 200 --json");

    s.set_mode("pointer");
    s.ptr_target_text = "0x1234".into();
    assert_eq!(build_search_command(&s).unwrap(), "search pointer WRAM 0x1234 --max-offset 256 --le --dec --json");
    s.has_search = true;
    assert_eq!(build_search_command(&s).unwrap(), "search pointer rescan 0x1234 --max-offset 256 --le --dec --json");

    assert_eq!(build_write_command(&s, "0x0100", "99").unwrap(), "write WRAM 0x0100 99 -w 2 --le --dec --json");
    assert_eq!(build_freeze_add_command(&s, "0x0100", Some("99")), "freeze add WRAM 0x0100 99 -w 2 --le --dec --json");
    assert_eq!(
        build_cheat_poke_command(&s, "0x0100", "99", "Infinite HP").unwrap(),
        "cheat poke WRAM 0x0100 99 -w 2 --le --dec --json \"Infinite HP\""
    );
    assert_eq!(build_cheat_from_freeze_command(7, false, "Max Coins"), "cheat from-freeze 0x7 --remove --json \"Max Coins\"");
}

#[test]
fn parses_search_freeze_mem_and_writers_json() {
    let (total, can_undo, hits) = parse_search_list(
        r#"{"total":2,"can_undo":true,"hits":[{"address":256,"addr_hex":"0x0100","value":"99","prev":"100","delta":"-1","raw":99}]}"#,
    )
    .unwrap();
    assert_eq!((total, can_undo, hits.len()), (2, true, 1));
    assert_eq!(hits[0].addr_hex, "0x0100");
    assert_eq!(hits[0].delta, "-1");

    let freezes = parse_freeze_list(
        r#"{"freezes":[{"id":3,"space":"WRAM","address":256,"addr_hex":"0x0100","value":99,"width":2,"big_endian":false,"blocked":false}]}"#,
    )
    .unwrap();
    assert_eq!(freezes.len(), 1);
    assert_eq!(freezes[0].id, 3);

    let rows = parse_mem_rows(r#"{"rows":[{"addr_hex":"0x0100","bytes":[65,66,null],"ascii":"AB"}]}"#).unwrap();
    assert_eq!(rows[0].hex_cols, "41 42   ");

    let (sup, adv, matches) =
        parse_writers(r#"{"supported":true,"advice":null,"matches":[{"addr_hex":"0x8010","mnemonic":"STA","operands":"$0100"}]}"#).unwrap();
    assert!(sup);
    assert!(adv.is_empty());
    assert_eq!(matches[0].mnemonic, "STA");
}

#[test]
fn compact_keypad_edits_decimal_hex_and_aob() {
    let mut s = sample_state();
    s.press_pad_key("9");
    s.press_pad_key("F");
    assert_eq!(s.value_text, "9");
    s.set_base("hex");
    s.press_pad_key("F");
    assert_eq!(s.value_text, "9F");
    s.press_pad_key("BKSP");
    assert_eq!(s.value_text, "9");
    s.set_mode("aob");
    s.press_pad_key("A");
    s.press_pad_key("?");
    s.press_pad_key("SPACE");
    s.press_pad_key("F");
    assert_eq!(s.aob_text, "A? F");
}

#[test]
fn parses_watch_summary_pointer_memfind_nudge_and_hex_ids() {
    let watch = parse_watch_summary(r#"{"hits":[{"pc":"0x8042","count":7},{"pc":32768,"count":2}]}"#).unwrap();
    assert_eq!(watch.len(), 2);
    assert_eq!(watch[0].pc_hex, "0x8042");
    assert_eq!(watch[0].count, 7);
    assert_eq!(watch[1].pc_hex, "0x8000");

    let (ptrs_total, ptrs) = parse_pointer_hits(
        r#"{"total":1,"hits":[{"base_addr":256,"base_hex":"0x0100","pointer_hex":"0x0200","offset_hex":"+0xC"}]}"#,
    )
    .unwrap();
    assert_eq!(ptrs_total, 1);
    assert_eq!(ptrs[0].delta, "+0xC");

    let (roms_count, roms) = parse_memfind_hits(
        r#"{"count":1,"hits":[{"address":16384,"addr_hex":"0x4000","bytes":[78,83]}]}"#,
    )
    .unwrap();
    assert_eq!(roms_count, 1);
    assert_eq!(roms[0].addr_hex, "0x4000");
    assert_eq!(roms[0].aob_bytes, "4E 53");

    let mut s = sample_state();
    s.set_op("eq");
    s.value_text = "99".into();
    s.nudge_value(5);
    assert_eq!(s.value_text, "104");
    s.set_base("hex");
    s.value_text = "FF".into();
    s.nudge_value(1);
    assert_eq!(s.value_text, "100");

    assert_eq!(build_cheat_from_freeze_command(12, true, "Max HP"), r#"cheat from-freeze 0xC --keep --json "Max HP""#);
}
