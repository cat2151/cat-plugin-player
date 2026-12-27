use super::*;
use crate::{chain::niner::CLAP_ID, ffi};
use std::{
    ffi::{c_char, c_void},
    time::{Duration, Instant},
};

unsafe extern "C" fn wake(_: *mut c_void) {}
unsafe extern "C" fn created(user: *mut c_void, id: i32, _: *const c_char) {
    unsafe { *(user as *mut Option<i32>) = Some(id) };
}

#[test]
#[ignore = "requires installed Niner CLAP"]
fn native_destroying_the_last_instance_keeps_the_process_alive() {
    let _dll = crate::native_library::load().unwrap();
    let candidate = (crate::patch_catalog::load().unwrap().into_iter())
        .find(|candidate| candidate.plugin_id == CLAP_ID)
        .expect("Niner in cmrt's catalog");
    let key = crate::config::PluginKey {
        format: "CLAP".into(),
        id: candidate.plugin_id,
        name: candidate.plugin_name,
        vendor: String::new(),
        bundle_path: candidate.bundle_path.to_string_lossy().into(),
    };
    let host = unsafe { ffi::Host::new(wake, std::ptr::null_mut()) }.unwrap();
    let plugin = host.restore_plugin(&key).unwrap();
    keep_loaded(&plugin);
    let mut id: Option<i32> = None;
    unsafe {
        host.create_instance(
            plugin.index,
            48000,
            256,
            created,
            &mut id as *mut _ as *mut c_void,
        )
    };
    let pump_until = |deadline: Instant, done: &dyn Fn() -> bool| {
        while !done() && Instant::now() < deadline {
            host.pump_startup();
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let slot = &raw const id;
    pump_until(Instant::now() + Duration::from_secs(30), &|| {
        unsafe { slot.read_volatile() }.is_some()
    });
    let id = id.expect("created in time");
    assert!(id >= 0, "creation failed");
    host.destroy_instance(id);
    // The thread left behind runs into unloaded code within this time.
    pump_until(Instant::now() + Duration::from_secs(2), &|| false);
}
