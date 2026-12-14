//! Views built on the C calls (mitsuami-calls), over the test's own core:
//! the widgets' suites run a second time through the C API, as a plug-in
//! builds them (DESIGN.md §14, "Proving it"). `MITSUAMI_CALLS=1` turns it
//! on for every `TestApp`; a test that passes on the core and fails here
//! has found a gap.

use std::ffi::c_char;

use mitsuami_core::Ui;
use mitsuami_ffi::*;

/// Whether this run builds views on the calls.
pub(crate) fn wanted() -> bool {
    std::env::var("MITSUAMI_CALLS").is_ok_and(|v| v == "1")
}

/// The C API's functions, as a plug-in has them: from the lookup the
/// library hands it.
fn api() -> &'static mitsuami_sys::Api {
    thread_local! {
        static API: &'static mitsuami_sys::Api = {
            type Lookup = unsafe extern "C" fn(MimiInstance, *const c_char, *mut PFN_mimiVoidFunction) -> MimiResult;
            type SysLookup = unsafe extern "C" fn(
                mitsuami_sys::MimiInstance,
                *const c_char,
                *mut mitsuami_sys::PFN_mimiVoidFunction,
            ) -> mitsuami_sys::MimiResult;
            // The same function: the two crates declare one ABI.
            let lookup = unsafe { std::mem::transmute::<Lookup, SysLookup>(host::proc_addr) };
            Box::leak(Box::new(unsafe { mitsuami_sys::Api::load(Some(lookup)) }.expect("every function")))
        };
    }
    API.with(|api| *api)
}

/// The app's callback: the test is the app, and hears its views itself.
unsafe extern "C" fn ignore(_: *const MimiEventDataBaseHeader, _: *mut std::ffi::c_void) {}

/// An instance attached to the test's core, and a `Ui` over its calls.
pub(crate) struct OnCalls {
    instance: MimiInstance,
    pub(crate) ui: Ui,
    /// The core's tasks the attached instance keeps running for its life,
    /// which aren't a test's to wait for.
    core_tasks: usize,
}

impl OnCalls {
    pub(crate) fn attach(core: &Ui) -> OnCalls {
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.OnCalls".as_ptr(),
                name: c"On the calls".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: 0,
            enabledExtensionNames: std::ptr::null(),
            pfnEventCallback: Some(ignore),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS, "an instance for the calls");
        assert_eq!(host::attach(instance, core), MIMI_SUCCESS, "the instance on the test's core");
        let ui = mitsuami_calls::Calls::start(api(), mitsuami_sys::MimiInstance(instance.0));
        OnCalls { instance, ui, core_tasks: mitsuami_core::UiCore::core(core).pending_tasks() }
    }

    /// The tasks a test waits for: its views', on the calls, and the core's
    /// but the instance's own.
    pub(crate) fn pending_tasks(&self, core: &Ui) -> usize {
        let calls = self.ui.host::<mitsuami_calls::Calls>().map_or(0, |calls| calls.pending_tasks());
        mitsuami_core::UiCore::core(core).pending_tasks().saturating_sub(self.core_tasks) + calls
    }

    /// What the calls couldn't carry, as they said it.
    pub(crate) fn gaps(&self) -> Vec<String> {
        self.ui.host::<mitsuami_calls::Calls>().map(|calls| calls.gaps()).unwrap_or_default()
    }
}

impl Drop for OnCalls {
    fn drop(&mut self) {
        let _ = mimiDestroyInstance(self.instance);
    }
}
