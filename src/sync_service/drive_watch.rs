//! Encrypted drives back after a suspend.
//!
//! Suspend (s2idle) switches USB and Thunderbolt devices off, and they come
//! back on wake as if plugged in again; an unlocked LUKS drive is cleaned
//! up (unmounted, locked) when it goes. As GNOME Shell does with a
//! passphrase in the keyring, a drive that vanished while mounted, and
//! whose passphrase the user chose to remember (`wayfinder::keyring`), is
//! unlocked and mounted again when it's back — so whatever waits for its
//! mount (a backup's .path unit, say) carries on. One the user unmounted is
//! left alone.
//!
//! With "Reconnect encrypted drives after sleep" on, Wayfinder also *holds*
//! the passphrase of a drive it unlocked while the drive is mounted
//! (`keyring::hold`), so it comes back after sleep without "Remember" being
//! ticked. The hold is let go of here when the drive is unmounted, when it's
//! unplugged while the machine is awake (that's deliberate: plugged in
//! again, it asks), and if it isn't back within `BACK_WITHIN` of waking
//! (taken away while the machine slept).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gio, glib};
use tokio::sync::mpsc::UnboundedSender;
use wayfinder::drives::{self, Watch};

use crate::Event;

/// How long after a mount goes the drive must still be there for it to
/// count as unmounted by the user.
const SETTLE: Duration = Duration::from_secs(3);
/// A drive that goes this soon after waking went with the sleep (the
/// disconnect may be heard just after the wake).
const AFTER_WAKE: Duration = Duration::from_secs(15);
/// How long after waking a drive held for has to come back.
const BACK_WITHIN: Duration = Duration::from_secs(120);
/// How often to look whether the machine has slept.
const LOOK_EVERY: Duration = Duration::from_secs(2);

struct State {
    watch: Watch,
    /// Mounted encrypted drives: mount root → (LUKS UUID, drive).
    mounts: HashMap<String, (String, String)>,
    tx: UnboundedSender<Event>,
    /// Time spent asleep since boot, at the last look (`watch_sleep`).
    slept: Duration,
    /// When the last sleep was noticed to have ended.
    woke_at: Option<Instant>,
}

impl State {
    /// Whether a drive going now went with a sleep.
    fn in_sleep(&self) -> bool {
        // (Asleep since the last look — the disconnect heard before the
        // next look sees it — or woke just now.)
        drives::slept_since(self.slept, drives::time_asleep())
            || self.woke_at.is_some_and(|t| t.elapsed() < AFTER_WAKE)
    }
}

/// Let go of the passphrase held for the LUKS container `luks`.
fn release(luks: &str, why: &str) {
    let uuid = drives::dashed_uuid(luks);
    if wayfinder::keyring::held(&uuid).is_some() {
        log::info!("letting go of the passphrase held for {uuid}: {why}");
        wayfinder::keyring::release(&uuid);
    }
}

/// Watch for encrypted drives, on a thread of its own running GLib's
/// default main context: GIO's volume monitor delivers its signals there,
/// not to a thread-default context pushed for it (a private context heard
/// nothing). Nothing else in the service uses the default context.
pub fn start(tx: UnboundedSender<Event>) {
    std::thread::spawn(move || {
        let ctx = glib::MainContext::default();
        let Ok(_owner) = ctx.acquire() else {
            log::warn!("can't watch encrypted drives: GLib's main context is in use");
            return;
        };
        {
            let monitor = gio::VolumeMonitor::get();
            let state = Rc::new(RefCell::new(State {
                watch: Watch::default(),
                mounts: HashMap::new(),
                tx,
                slept: drives::time_asleep(),
                woke_at: None,
            }));
            watch_sleep(&state);
            for m in monitor.mounts() {
                mount_added(&state, &m);
            }
            {
                let state = state.clone();
                monitor.connect_mount_added(move |_, m| mount_added(&state, m));
            }
            {
                let state = state.clone();
                monitor.connect_mount_removed(move |monitor, m| mount_removed(&state, monitor, m));
            }
            {
                let state = state.clone();
                monitor.connect_drive_disconnected(move |monitor, d| {
                    if let Some(id) = drive_id(d) {
                        let in_sleep = state.borrow().in_sleep();
                        log::info!(
                            "drive {id} disconnected{}",
                            if in_sleep { " (with sleep)" } else { "" }
                        );
                        let gone = state.borrow_mut().watch.drive_gone(&id, in_sleep);
                        let awaiting = !gone.is_empty();
                        for (luks, in_sleep) in gone {
                            if !in_sleep {
                                release(&luks, "unplugged while awake");
                            }
                        }
                        // After a wake, news comes all at once: it may be
                        // back already, its return heard before its going.
                        if awaiting {
                            for v in monitor.volumes() {
                                volume_added(&state, &v);
                            }
                        }
                    }
                });
            }
            {
                let state = state.clone();
                monitor.connect_volume_added(move |_, v| volume_added(&state, v));
            }
            // (Kept alive by the loop below.)
            let _monitor = monitor;
            glib::MainLoop::new(Some(&ctx), false).run();
        }
    });
}

fn drive_id(drive: &gio::Drive) -> Option<String> {
    drive
        .identifier(gio::DRIVE_IDENTIFIER_KIND_UNIX_DEVICE)
        .map(|s| s.to_string())
        .or_else(|| Some(drive.name().to_string()))
}

fn mount_root(m: &gio::Mount) -> Option<String> {
    m.root().path().map(|p| p.to_string_lossy().into_owned())
}

fn mount_added(state: &Rc<RefCell<State>>, m: &gio::Mount) {
    let Some(luks) = m
        .volume()
        .and_then(|v| v.identifier(gio::VOLUME_IDENTIFIER_KIND_UNIX_DEVICE))
        .and_then(|d| drives::luks_of_device(&d))
    else {
        return;
    };
    let (Some(root), Some(drive)) = (mount_root(m), m.drive().as_ref().and_then(drive_id)) else {
        return;
    };
    log::info!("watching encrypted drive at {root} (on {drive})");
    let mut s = state.borrow_mut();
    s.watch.mounted(&luks, &drive);
    s.mounts.insert(root, (luks, drive));
}

fn mount_removed(state: &Rc<RefCell<State>>, monitor: &gio::VolumeMonitor, m: &gio::Mount) {
    let Some(root) = mount_root(m) else { return };
    let Some((luks, drive)) = state.borrow_mut().mounts.remove(&root) else {
        return;
    };
    log::info!("encrypted drive at {root} unmounted or gone");
    state.borrow_mut().watch.unmounted(&luks);
    // Unmounted by the user, if its drive is still here a moment later.
    let state = state.clone();
    let monitor = monitor.clone();
    glib::timeout_add_local_once(SETTLE, move || {
        let present = monitor
            .connected_drives()
            .iter()
            .any(|d| drive_id(d).as_deref() == Some(drive.as_str()));
        // (Gone with the drive instead, and back already: awaited, so
        // its passphrase is kept.)
        if present && state.borrow_mut().watch.settle(&luks) {
            release(&luks, "unmounted");
        }
    });
}

fn volume_added(state: &Rc<RefCell<State>>, vol: &gio::Volume) {
    let Some(uuid) = vol.uuid().map(|u| u.to_string()) else {
        return;
    };
    if !state.borrow().watch.is_awaited(&uuid) {
        return;
    }
    // Only with its passphrase remembered or held (the user's say-so, by
    // "Remember" or the setting): otherwise it waits, locked, to be chosen
    // in Wayfinder.
    let pass = wayfinder::keyring::recall(&uuid).or_else(|| {
        wayfinder::state::load_reconnect_drives()
            .then(|| wayfinder::keyring::held(&uuid))
            .flatten()
    });
    let Some(pass) = pass else {
        log::info!("{uuid} is back, but no passphrase is remembered or held for it");
        state.borrow_mut().watch.returned(&uuid);
        return;
    };
    if !state.borrow_mut().watch.returned(&uuid) || !vol.can_mount() {
        return;
    }
    let name = vol.name().to_string();
    log::info!("{name} is back: unlocking it");
    let op = gio::MountOperation::new();
    let given = Rc::new(std::cell::Cell::new(false));
    op.connect_ask_password(move |op, _, _, _, _| {
        // Asked again: the remembered passphrase didn't work.
        if given.replace(true) {
            op.reply(gio::MountOperationResult::Aborted);
            return;
        }
        op.set_password(Some(&pass));
        op.set_password_save(gio::PasswordSave::Never);
        op.reply(gio::MountOperationResult::Handled);
    });
    let tx = state.borrow().tx.clone();
    let mounted = vol.clone();
    vol.mount(
        gio::MountMountFlags::NONE,
        Some(&op),
        gio::Cancellable::NONE,
        move |result| {
            let (path, message) = match result {
                Ok(()) => {
                    let path = mounted
                        .get_mount()
                        .and_then(|m| mount_root(&m))
                        .unwrap_or_default();
                    (path, format!("{name} is back: unlocked and mounted again."))
                }
                Err(e) => {
                    log::warn!("couldn't unlock {name} again: {e}");
                    let wrong = e.message().contains("passphrase")
                        || e.message().contains("Operation not permitted");
                    if wrong {
                        // Changed since: forgotten, so Wayfinder asks.
                        wayfinder::keyring::forget(&uuid);
                        wayfinder::keyring::release(&uuid);
                    }
                    (
                        String::new(),
                        format!("{name} is back, but couldn't be unlocked: {}", e.message()),
                    )
                }
            };
            log::info!("{message}");
            let _ = tx.send(Event::DriveBack(path, message));
        },
    );
}

/// Notice each sleep, by the kernel's count of time spent asleep (the
/// boot-time clock less the monotonic one): to tell a drive gone with the
/// sleep from one unplugged, and to let go of what hasn't come back soon
/// after waking. (Not logind's PrepareForSleep: around a suspend the
/// service is frozen and thawed, and that signal wasn't heard in time, or
/// at all.)
fn watch_sleep(state: &Rc<RefCell<State>>) {
    let state = state.clone();
    glib::timeout_add_local(LOOK_EVERY, move || {
        let now = drives::time_asleep();
        let mut s = state.borrow_mut();
        if drives::slept_since(s.slept, now) {
            log::info!("woke from sleep");
            s.woke_at = Some(Instant::now());
            let state = state.clone();
            glib::timeout_add_local_once(BACK_WITHIN, move || {
                // (Still awaited: not back. Remembered ones may yet come
                // back; a passphrase only held is let go of.)
                for luks in state.borrow().watch.awaited() {
                    release(&luks, "not back within two minutes of waking");
                }
            });
        }
        s.slept = now;
        glib::ControlFlow::Continue
    });
}
