//! Observing nodes' sizes, and the observers' registry.

use super::*;

thread_local! {
    pub(crate) static OBSERVERS: RefCell<HashMap<u64, Owner>> = RefCell::new(HashMap::new());
    pub(crate) static NEXT_OBSERVER: Cell<u64> = const { Cell::new(1) };
}

/// Calls `callback(user, id, width, height)` with a node's size after each
/// layout that changes it, and now: a container query, as `use_size` is.
/// For a window, its content's size, as `use_viewport` is. Zero until its
/// first layout. Returns the observer, never 0, which goes with the node or
/// with `mitsuami_unobserve`; 0 if it fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_observe_size(
    id: u32,
    callback: extern "C" fn(*mut c_void, u32, f32, f32),
    user: *mut c_void,
) -> u64 {
    let user = user as usize;
    guard(|| {
        let ui = ui()?;
        if ui.kind(node(id)).is_none() {
            return Err(format!("no node {id}"));
        }
        let observer = NEXT_OBSERVER.with(|n| n.replace(n.get() + 1));
        let owner = Owner::new_root();
        owner.with(|| {
            mitsuami::reactive::provide(ui.clone());
            let target = mitsuami::core::node_ref();
            target.attach(&ui, node(id));
            let size = mitsuami::core::use_size(target);
            watch(
                move || size.get(),
                move |now, _| {
                    if guard(|| {
                        callback(user as *mut c_void, id, now.width, now.height);
                        Ok(())
                    })
                    .is_none()
                    {
                        eprintln!("mitsuami: a size callback panicked");
                    }
                },
            );
        });
        // Now, as `use_size` starts from the size the node has.
        let now = ui.frame(node(id)).map(|f| f.size).unwrap_or(Size::ZERO);
        callback(user as *mut c_void, id, now.width, now.height);
        OBSERVERS.with(|o| o.borrow_mut().insert(observer, owner));
        // Gone with the node too; disposing twice does nothing.
        free_with_node(&ui, node(id), owner);
        Ok(observer)
    })
    .unwrap_or(0)
}

/// Stops an observer (`mitsuami_observe_size`,
/// `mitsuami_on_language_changed`): its callback isn't called again. False
/// if it's gone already.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_unobserve(observer: u64) -> bool {
    guard(|| match OBSERVERS.with(|o| o.borrow_mut().remove(&observer)) {
        Some(owner) if owner.is_alive() => {
            owner.dispose();
            Ok(())
        }
        _ => Err(format!("no observer {observer}")),
    })
    .is_some()
}
