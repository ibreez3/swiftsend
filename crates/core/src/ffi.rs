use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::OnceLock;

type EventCallback = extern "C" fn(event_type: i32, payload: *const c_char);

static EVENT_CALLBACK: OnceLock<EventCallback> = OnceLock::new();

#[allow(dead_code)]
fn emit_event(event_type: i32, payload: &str) {
    if let Some(cb) = EVENT_CALLBACK.get() {
        if let Ok(c_str) = CString::new(payload) {
            cb(event_type, c_str.as_ptr());
        }
    }
}

#[allow(dead_code)]
fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr).to_str().ok() }.map(|s| s.to_string())
}

fn string_to_c_str(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

#[no_mangle]
pub extern "C" fn swiftsend_set_event_callback(cb: EventCallback) {
    let _ = EVENT_CALLBACK.set(cb);
}

#[no_mangle]
pub extern "C" fn swiftsend_init(_config_path: *const c_char) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn swiftsend_get_version() -> *mut c_char {
    string_to_c_str(env!("CARGO_PKG_VERSION").to_string())
}

#[no_mangle]
pub extern "C" fn swiftsend_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe { let _ = CString::from_raw(s); }
    }
}

#[no_mangle]
pub extern "C" fn swiftsend_generate_keypair() -> *mut c_char {
    let kp = crate::identity::Keypair::generate();
    let json = serde_json::json!({
        "public_key_hex": hex::encode(kp.public_key()),
    });
    string_to_c_str(json.to_string())
}

#[no_mangle]
pub extern "C" fn swiftsend_register(nickname: *const c_char) -> *mut c_char {
    let nickname = c_str_to_string(nickname).unwrap_or_default();
    string_to_c_str(serde_json::json!({"nickname": nickname}).to_string())
}

#[no_mangle]
pub extern "C" fn swiftsend_get_user_id() -> *mut c_char {
    string_to_c_str(String::new())
}

#[no_mangle]
pub extern "C" fn swiftsend_get_nickname() -> *mut c_char {
    string_to_c_str(String::new())
}

#[no_mangle]
pub extern "C" fn swiftsend_get_online_peers() -> *mut c_char {
    string_to_c_str("[]".to_string())
}

#[no_mangle]
pub extern "C" fn swiftsend_send_file(_peer_id: *const c_char, _file_path: *const c_char) -> *mut c_char {
    string_to_c_str(String::new())
}

#[no_mangle]
pub extern "C" fn swiftsend_cancel_transfer(_transfer_id: *const c_char) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn swiftsend_heartbeat() -> i32 {
    0
}
