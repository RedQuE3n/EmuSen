use super::*;

#[test]
fn a_preset_crosses_back_from_the_document_its_reader_answers_with() {
    let text = r#"{"path":"/p/a.slangp","passes":[{"shader":"/p/a.slang","alias":null,"linear":true,"wrap":2,"type_x":0,"type_y":2,"scale_x":1073741824,"scale_y":4290772992,"float":false,"srgb":true,"mipmap":false,"mod":-3},{"shader":"/p/b.slang","alias":"B","linear":false,"wrap":0,"type_x":1,"type_y":1,"scale_x":1065353216,"scale_y":1065353216,"float":true,"srgb":false,"mipmap":true,"mod":0}],"textures":[{"name":"Lut","path":"/p/lut.png","linear":true,"wrap":3,"mipmap":true}],"parameters":[["gain",1056964608]]}"#;
    let preset = preset_of(&serde_json::from_str::<Value>(text).unwrap()).unwrap();
    assert_eq!(preset.path, "/p/a.slangp");
    assert_eq!((preset.passes.len(), preset.passes[0].alias.as_deref(), preset.passes[1].alias.as_deref()), (2, None, Some("B")));
    assert_eq!((preset.passes[0].wrap, preset.passes[0].scale_type_x, preset.passes[0].scale_type_y), (Wrap::Repeat, ScaleType::Source, ScaleType::Absolute));
    assert_eq!((preset.passes[0].scale_x, preset.passes[0].scale_y.to_bits(), preset.passes[0].frame_count_mod), (2.0, 0xFFC0_0000, -3));
    assert!(preset.passes[0].srgb_framebuffer && preset.passes[1].float_framebuffer && preset.passes[1].mipmap_input && !preset.passes[1].filter_linear);
    assert_eq!(preset.textures, vec![TextureSpec { name: "Lut".into(), path: "/p/lut.png".into(), linear: true, wrap: Wrap::MirroredRepeat, mipmap: true }]);
    assert_eq!(preset.parameters, vec![("gain".to_string(), 0.5)]);
    // A preset with no pass, or with a member of the wrong kind, is not one.
    assert!(preset_of(&serde_json::from_str::<Value>(r#"{"path":"/p","passes":[],"textures":[],"parameters":[]}"#).unwrap()).is_none());
    assert!(preset_of(&serde_json::from_str::<Value>(&text.replace("\"wrap\":2", "\"wrap\":9")).unwrap()).is_none());
    assert!(preset_of(&serde_json::from_str::<Value>(&text.replace("\"linear\":true,\"wrap\":2", "\"wrap\":2")).unwrap()).is_none());
}

#[test]
fn a_failure_to_build_waits_as_a_document_and_a_null_handle_is_a_status() {
    assert_eq!(refuse(&Failure::Compile("a.slang (Vertex) does not compile:\nwords".into())), status::PARSE);
    let mut out = [0u8; 256];
    let length = unsafe { crate::serenity::emusen_serenity_take(out.as_mut_ptr(), out.len()) } as usize;
    let waiting = serde_json::from_str::<Value>(std::str::from_utf8(&out[..length]).unwrap()).unwrap();
    assert_eq!(waiting.get("fail").and_then(Value::as_str), Some("compile"));
    assert_eq!(waiting.get("message").and_then(Value::as_str), Some("a.slang (Vertex) does not compile:\nwords"));
    assert_eq!(refuse(&Failure::Device("vkCreateImage returned ErrorOutOfDeviceMemory".into())), status::DEVICE);
    assert_eq!(refuse(&Failure::Overflow), status::BAD_ARGUMENT);
    leave(None);
    assert_eq!(unsafe { crate::serenity::emusen_serenity_take(out.as_mut_ptr(), out.len()) }, 0);

    assert!(unsafe { emusen_serenity_chain_new(std::ptr::null(), b"{}".as_ptr(), 2, std::ptr::null(), 0, 1) }.is_null());
    assert_eq!(unsafe { emusen_serenity_chain_advance(std::ptr::null(), std::ptr::null(), 0, 1, 1, 1) }, status::NULL);
    assert_eq!(unsafe { emusen_serenity_chain_render(std::ptr::null(), 1, 1, std::ptr::null_mut(), 0) }, status::NULL as i64);
    assert_eq!(unsafe { emusen_serenity_device_name(std::ptr::null(), std::ptr::null_mut(), 0) }, status::NULL as i64);
    assert_eq!(unsafe { emusen_serenity_device_raw(std::ptr::null(), RAW_DEVICE) }, 0);
    assert_eq!(unsafe { emusen_serenity_chain_get(std::ptr::null(), CHAIN_MAX_LENT) }, 3);
    assert_eq!(emusen_serenity_lent_release(0), status::ABSENT);
    assert_eq!(std::mem::size_of::<LentOut>(), 48);
}

mod vulkan_gpu {
    use super::*;

    /// On the RX 6800 (EMUSEN_GPU_DEVICE names another): `_new` matches `_new_for` and an absent name is refused.
    #[test]
    fn a_device_made_for_no_host_is_the_card_by_its_name_and_an_absent_name_is_refused() {
        let wanted = std::env::var("EMUSEN_GPU_DEVICE").unwrap_or_else(|_| "6800".into());
        Device::card_named(&wanted).unwrap_or_else(|| panic!("Vulkan hardware device matching {wanted:?} required"));
        let name_of = |h: *const DeviceHandle| {
            let mut out = [0u8; 256];
            let n = unsafe { emusen_serenity_device_name(h, out.as_mut_ptr(), out.len()) };
            String::from_utf8_lossy(&out[..n.max(0) as usize]).into_owned()
        };
        let plain = unsafe { emusen_serenity_device_new(wanted.as_ptr(), wanted.len(), 0) };
        assert!(!plain.is_null(), "a device named {wanted}");
        let named = name_of(plain);
        assert!(named.to_lowercase().contains(&wanted.to_lowercase()), "{named}");
        let host = unsafe { emusen_serenity_device_new_for(wanted.as_ptr(), wanted.len(), 0, std::ptr::null(), 0, std::ptr::null(), 0) };
        assert_eq!(name_of(host), named);
        unsafe { emusen_serenity_device_free(host) };
        unsafe { emusen_serenity_device_free(plain) };
        let absent = "no card is named this";
        assert!(unsafe { emusen_serenity_device_new(absent.as_ptr(), absent.len(), 0) }.is_null());
        let mut words = [0u8; 512];
        let n = unsafe { crate::emusen_platform_last_error(words.as_mut_ptr(), words.len()) };
        assert!(n > 0, "the words why");
    }

    #[test]
    fn freed_device_handle_is_rejected_by_lender_without_uaf() {
        let wanted = std::env::var("EMUSEN_GPU_DEVICE").unwrap_or_else(|_| "6800".into());
        Device::card_named(&wanted).unwrap_or_else(|| panic!("Vulkan hardware device matching {wanted:?} required"));
        let h = unsafe { emusen_serenity_device_new(wanted.as_ptr(), wanted.len(), 0) };
        assert!(!h.is_null(), "a device named {wanted}");
        let addr = h as usize;
        let live_lend = lend_new_by_addr(addr).expect("live device lends");
        drop(live_lend);
        assert_eq!(unsafe { emusen_serenity_device_free(h) }, 0);
        assert!(matches!(lend_new_by_addr(addr), Err((code, _)) if code == status::DEVICE));
        assert!(matches!(ring_new_by_addr(addr, 64, 64, 3), Err((code, _)) if code == status::DEVICE));
    }
}

#[test]
fn device_by_addr_rejects_null_and_unknown_addresses() {
    assert!(matches!(device_by_addr(0), Err((code, _)) if code == status::NULL));
    assert!(matches!(device_by_addr(0xDEAD_BEEF), Err((code, _)) if code == status::DEVICE));
}

#[test]
fn a_format_is_parsed_or_the_fallback_given() {
    let mut format = 0;
    assert_eq!(unsafe { emusen_serenity_parse_format(b"R16G16B16A16_SFLOAT".as_ptr(), 19, 37, &mut format) }, 0);
    assert_eq!(format, 97);
    assert_eq!(unsafe { emusen_serenity_parse_format(b"nothing".as_ptr(), 7, -7, &mut format) }, 0);
    assert_eq!(format, -7);
    assert_eq!(unsafe { emusen_serenity_parse_format(b"".as_ptr(), 0, 43, &mut format) }, 0);
    assert_eq!(format, 43);
}

#[test]
fn lut_pixels_rejects_negative_zero_overflow_and_short_buffers() {
    let data = [0u8; 64];
    assert!(lut_pixels(2, 2, &data).is_some());
    assert!(lut_pixels(0, 2, &data).is_none());
    assert!(lut_pixels(2, -1, &data).is_none());
    assert!(lut_pixels(-2, -2, &data).is_none());
    assert!(lut_pixels(16384, 65536, &[]).is_none());
    assert!(lut_pixels(i32::MAX, i32::MAX, &data).is_none());
    assert!(lut_pixels(5, 4, &data).is_none());
}
