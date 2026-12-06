use super::*;

#[test]
fn a_simulated_set_seen_through_the_c_layer_opens_reads_and_closes_its_pads() {
    let pad = unsafe { emusen_endymion_sim_pad_new(b"/dev/input/x".as_ptr(), 12) };
    unsafe { emusen_endymion_sim_pad_set_text(pad, PAD_NAME, b"Pad".as_ptr(), 3) };
    let set = emusen_endymion_sim_set_new();
    unsafe { emusen_endymion_sim_set_connect(set, pad) };
    let pads = unsafe { emusen_endymion_pads_new(DEVICES_SIMULATED, set, std::ptr::null(), 0) };
    let mut events = [PadEventC::default(); 1];
    assert_eq!(unsafe { emusen_endymion_pads_start(pads, events.as_mut_ptr(), 0) }, 1, "an event that does not fit waits");
    assert_eq!(unsafe { emusen_endymion_pads_take(pads, events.as_mut_ptr(), 1) }, 1);
    assert_eq!(events[0], PadEventC { kind: 0, announce: 0, key: 1 });
    unsafe { emusen_endymion_sim_pad_press(pad, 0, 1) };
    assert_eq!(unsafe { emusen_endymion_pads_get(pads, 1, PADS_RAW_PRESSED, 0) }, 1);
    let mut name = [0u8; 8];
    assert_eq!(unsafe { emusen_endymion_pads_text(pads, 1, PADS_NAME, name.as_mut_ptr(), 8) }, 3);
    assert_eq!(&name[..3], b"Pad");
    assert_eq!(unsafe { emusen_endymion_sim_set_get(set, SET_OPEN_HANDLES) }, 1);
    unsafe { emusen_endymion_pads_close_all(pads) };
    assert_eq!(unsafe { emusen_endymion_sim_set_get(set, SET_OPEN_HANDLES) }, 0);
    unsafe {
        emusen_endymion_pads_free(pads);
        emusen_endymion_sim_set_free(set);
        emusen_endymion_sim_pad_free(pad);
    }
}

#[test]
fn nothing_that_needs_sdl_is_made_before_sdl_is_lent() {
    if SDL.get().is_none() {
        assert!(emusen_endymion_ui_new().is_null());
        assert!(unsafe { emusen_endymion_pads_new(DEVICES_SDL, std::ptr::null(), std::ptr::null(), 0) }.is_null());
    }
    assert_eq!(unsafe { emusen_endymion_sdl_lend(std::ptr::null_mut()) }, if SDL.get().is_some() { 0 } else { status::NULL });
}
