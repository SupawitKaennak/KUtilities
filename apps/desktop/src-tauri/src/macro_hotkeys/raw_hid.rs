//! Raw HID button transitions, independent of keyboard and mouse hooks.
//! Raw reports are decoded by Windows and never persisted or logged.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HidButton {
    pub vendor_id: u16,
    pub product_id: u16,
    pub collection_page: u16,
    pub collection_usage: u16,
    pub usage_page: u16,
    pub usage: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub virtual_key: Option<u16>,
}
impl HidButton {
    pub fn is_raw_keyboard(self) -> bool {
        self.collection_page == 1
            && self.collection_usage == 6
            && self.usage_page == 7
            && self.device_id.is_some()
    }
    fn identity(self) -> (u16, u16, u16, u16, u16, u16, Option<u32>) {
        (
            self.vendor_id,
            self.product_id,
            self.collection_page,
            self.collection_usage,
            self.usage_page,
            self.usage,
            self.device_id,
        )
    }
}
impl PartialEq for HidButton {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}
impl Eq for HidButton {}
impl std::hash::Hash for HidButton {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.identity(), state)
    }
}
impl PartialOrd for HidButton {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HidButton {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.identity().cmp(&other.identity())
    }
}
/// Decode Windows keyboard make/break reports without retaining the device path or text.
fn keyboard_button(
    device_id: u32,
    make_code: u16,
    flags: u16,
    virtual_key: u16,
) -> Option<(HidButton, bool)> {
    if make_code == 0 || make_code >= 0xff || virtual_key == 0xff {
        return None;
    }
    let scan = make_code
        | if flags & 2 != 0 {
            0x100
        } else if flags & 4 != 0 {
            0x200
        } else {
            0
        };
    Some((
        HidButton {
            vendor_id: 0,
            product_id: 0,
            collection_page: 1,
            collection_usage: 6,
            usage_page: 7,
            usage: scan,
            device_id: Some(device_id),
            virtual_key: Some(virtual_key),
        },
        flags & 1 == 0,
    ))
}
fn device_fingerprint(name: &[u16]) -> u32 {
    let mut hash = 2166136261u32;
    for unit in name.iter().copied().filter(|v| *v != 0) {
        for byte in unit.to_le_bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
        }
    }
    hash
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HidEvent {
    pub button: HidButton,
    pub down: bool,
}

fn report_range(
    total: usize,
    offset: usize,
    size: u32,
    count: u32,
) -> Option<std::ops::Range<usize>> {
    if size == 0 || count > 4096 {
        return None;
    }
    let bytes = (size as usize).checked_mul(count as usize)?;
    let end = offset.checked_add(bytes)?;
    (end <= total).then_some(offset..end)
}

/// HID reports are snapshots; compare each report ID separately so a report
/// from another collection does not accidentally release a held button.
#[derive(Default)]
struct ReportStates {
    reports: HashMap<(usize, u8), BTreeSet<HidButton>>,
}
impl ReportStates {
    fn all(&self) -> BTreeSet<HidButton> {
        self.reports
            .values()
            .flat_map(|buttons| buttons.iter().copied())
            .collect()
    }
    fn transitions(before: &BTreeSet<HidButton>, after: &BTreeSet<HidButton>) -> Vec<HidEvent> {
        let mut events: Vec<_> = before
            .difference(after)
            .map(|button| HidEvent {
                button: *button,
                down: false,
            })
            .collect();
        events.extend(after.difference(before).map(|button| HidEvent {
            button: *button,
            down: true,
        }));
        events
    }
    fn update(&mut self, device: usize, report: u8, current: BTreeSet<HidButton>) -> Vec<HidEvent> {
        let before = self.all();
        if current.is_empty() {
            self.reports.remove(&(device, report));
        } else {
            self.reports.insert((device, report), current);
        }
        Self::transitions(&before, &self.all())
    }
    fn remove(&mut self, device: usize) -> Vec<HidEvent> {
        let before = self.all();
        self.reports.retain(|(handle, _), _| *handle != device);
        Self::transitions(&before, &self.all())
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        cell::RefCell,
        collections::HashSet,
        ffi::c_void,
        mem::{offset_of, size_of},
        ptr,
        sync::{
            Arc, Mutex, OnceLock,
            atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
            mpsc,
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Devices::HumanInterfaceDevice::*,
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::*, WindowsAndMessaging::*},
    };
    struct Subscriber {
        sender: mpsc::Sender<HidEvent>,
        notify: Option<u32>,
        keyboard: bool,
        filter: Option<Vec<HidButton>>,
    }
    type Subscribers = Arc<Mutex<HashMap<u64, Subscriber>>>;
    pub const HID_EVENT_MESSAGE: u32 = WM_APP + 0x48;
    struct Worker {
        stop: Arc<AtomicBool>,
        handle: JoinHandle<()>,
    }
    struct Service {
        worker: Mutex<Option<Worker>>,
        subscribers: Subscribers,
        keyboard_requested: Arc<AtomicBool>,
        keyboard_status: Arc<AtomicU8>,
        next: AtomicU64,
    }
    static SERVICE: OnceLock<Service> = OnceLock::new();
    fn service() -> &'static Service {
        SERVICE.get_or_init(|| Service {
            worker: Mutex::new(None),
            subscribers: Arc::new(Mutex::new(HashMap::new())),
            keyboard_requested: Arc::new(AtomicBool::new(false)),
            keyboard_status: Arc::new(AtomicU8::new(0)),
            next: AtomicU64::new(1),
        })
    }
    pub struct Subscription {
        id: u64,
        pub receiver: mpsc::Receiver<HidEvent>,
    }
    impl Drop for Subscription {
        fn drop(&mut self) {
            let service = service();
            if let Ok(mut worker) = service.worker.lock() {
                let empty = if let Ok(mut s) = service.subscribers.lock() {
                    s.remove(&self.id);
                    service
                        .keyboard_requested
                        .store(s.values().any(|v| v.keyboard), Ordering::Release);
                    s.is_empty()
                } else {
                    false
                };
                if empty {
                    if let Some(old) = worker.take() {
                        old.stop.store(true, Ordering::Release);
                        let _ = old.handle.join();
                    }
                }
            }
        }
    }
    pub fn subscribe(
        notify: Option<u32>,
        keyboard: bool,
        filter: Option<Vec<HidButton>>,
    ) -> Result<Subscription, String> {
        let service = service();
        let mut worker = service.worker.lock().map_err(|e| e.to_string())?;
        let id = service.next.fetch_add(1, Ordering::Relaxed);
        let (tx, receiver) = mpsc::channel();
        service
            .subscribers
            .lock()
            .map_err(|e| e.to_string())?
            .insert(
                id,
                Subscriber {
                    sender: tx,
                    notify,
                    keyboard,
                    filter,
                },
            );
        if keyboard {
            service.keyboard_requested.store(true, Ordering::Release);
        }
        if worker.is_none() {
            let stop = Arc::new(AtomicBool::new(false));
            let other = Arc::clone(&stop);
            let subscribers = Arc::clone(&service.subscribers);
            let keyboard_requested = Arc::clone(&service.keyboard_requested);
            let keyboard_status = Arc::clone(&service.keyboard_status);
            let (tx, rx) = mpsc::sync_channel(1);
            let handle = thread::spawn(move || {
                run(subscribers, other, keyboard_requested, keyboard_status, tx)
            });
            match rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(())) => *worker = Some(Worker { stop, handle }),
                other => {
                    stop.store(true, Ordering::Release);
                    let _ = handle.join();
                    service.subscribers.lock().ok().map(|mut s| s.remove(&id));
                    return Err(format!("Raw HID ไม่พร้อม: {other:?}"));
                }
            }
        }
        if keyboard {
            let deadline = Instant::now() + Duration::from_secs(3);
            while service.keyboard_status.load(Ordering::Acquire) == 0 && Instant::now() < deadline
            {
                thread::sleep(Duration::from_millis(10));
            }
            if service.keyboard_status.load(Ordering::Acquire) != 1 {
                if let Ok(mut s) = service.subscribers.lock() {
                    s.remove(&id);
                    service
                        .keyboard_requested
                        .store(s.values().any(|v| v.keyboard), Ordering::Release);
                }
                if service
                    .subscribers
                    .lock()
                    .map(|s| s.is_empty())
                    .unwrap_or(false)
                {
                    if let Some(old) = worker.take() {
                        old.stop.store(true, Ordering::Release);
                        let _ = old.handle.join();
                    }
                }
                return Err("ไม่สามารถเปิด Raw Keyboard ได้".into());
            }
        }
        Ok(Subscription { id, receiver })
    }
    struct Device {
        vendor: u16,
        product: u16,
        page: u16,
        usage: u16,
        preparsed: Vec<usize>,
        report_ids: bool,
        max_buttons: u32,
    }
    struct Context {
        subscribers: Subscribers,
        devices: HashMap<usize, Device>,
        reports: ReportStates,
        registered: HashSet<(u16, u16)>,
        keyboard_previous: Option<Option<RAWINPUTDEVICE>>,
        keyboard_names: HashMap<usize, u32>,
        keyboard_pressed: HashMap<(usize, u16), HidButton>,
    }
    thread_local! {static CTX:RefCell<Option<Context>>=const{RefCell::new(None)};}
    fn broadcast(events: Vec<HidEvent>) {
        CTX.with(|ctx| {
            let ctx = ctx.borrow();
            if let Some(ctx) = ctx.as_ref() {
                if let Ok(mut list) = ctx.subscribers.lock() {
                    list.retain(|_, subscriber| {
                        let selected: Vec<_> = events
                            .iter()
                            .filter(|event| {
                                !event.button.is_raw_keyboard()
                                    || (subscriber.keyboard
                                        && subscriber
                                            .filter
                                            .as_ref()
                                            .is_none_or(|filter| filter.contains(&event.button)))
                            })
                            .collect();
                        let ok = selected
                            .iter()
                            .all(|event| subscriber.sender.send(**event).is_ok());
                        if ok && !selected.is_empty() {
                            if let Some(id) = subscriber.notify {
                                unsafe {
                                    PostThreadMessageW(id, HID_EVENT_MESSAGE, 0, 0);
                                }
                            }
                        }
                        ok
                    });
                }
            }
        });
    }
    fn info(handle: *mut c_void) -> Option<RID_DEVICE_INFO_HID> {
        unsafe {
            let mut info = RID_DEVICE_INFO::default();
            info.cbSize = size_of::<RID_DEVICE_INFO>() as u32;
            let mut size = info.cbSize;
            let result = GetRawInputDeviceInfoW(
                handle,
                RIDI_DEVICEINFO,
                &mut info as *mut _ as *mut c_void,
                &mut size,
            );
            if result == u32::MAX || info.dwType != RIM_TYPEHID {
                return None;
            }
            Some(info.Anonymous.hid)
        }
    }
    fn device(handle: *mut c_void) -> Option<Device> {
        unsafe {
            let info = info(handle)?;
            let mut len = 0;
            GetRawInputDeviceInfoW(handle, RIDI_PREPARSEDDATA, ptr::null_mut(), &mut len);
            if len == 0 || len > 1024 * 1024 {
                return None;
            }
            let mut memory = vec![0usize; (len as usize).div_ceil(size_of::<usize>())];
            if GetRawInputDeviceInfoW(
                handle,
                RIDI_PREPARSEDDATA,
                memory.as_mut_ptr() as *mut c_void,
                &mut len,
            ) == u32::MAX
            {
                return None;
            }
            let prep = memory.as_ptr() as isize;
            let mut caps = HIDP_CAPS::default();
            if HidP_GetCaps(prep, &mut caps) != HIDP_STATUS_SUCCESS {
                return None;
            }
            let mut n = caps.NumberInputButtonCaps;
            let mut buttons = vec![HIDP_BUTTON_CAPS::default(); n as usize];
            if n > 0
                && HidP_GetButtonCaps(HidP_Input, buttons.as_mut_ptr(), &mut n, prep)
                    != HIDP_STATUS_SUCCESS
            {
                return None;
            }
            let report_ids = buttons.iter().take(n as usize).any(|c| c.ReportID != 0);
            let max_buttons = HidP_MaxUsageListLength(HidP_Input, 0, prep);
            if max_buttons == 0 || max_buttons > 4096 {
                return None;
            }
            Some(Device {
                vendor: info.dwVendorId as u16,
                product: info.dwProductId as u16,
                page: info.usUsagePage,
                usage: info.usUsage,
                preparsed: memory,
                report_ids,
                max_buttons,
            })
        }
    }
    fn register(hwnd: HWND) {
        unsafe {
            let mut count = 0;
            let size = size_of::<RAWINPUTDEVICELIST>() as u32;
            if GetRawInputDeviceList(ptr::null_mut(), &mut count, size) == u32::MAX || count > 8192
            {
                return;
            }
            let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize];
            let actual = GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size);
            if actual == u32::MAX {
                return;
            }
            let mut classes = HashSet::new();
            for item in list.iter().take(actual as usize) {
                if item.dwType != RIM_TYPEHID {
                    continue;
                }
                if let Some(i) = info(item.hDevice) {
                    if (i.usUsagePage, i.usUsage) != (1, 2) && (i.usUsagePage, i.usUsage) != (1, 6)
                    {
                        classes.insert((i.usUsagePage, i.usUsage));
                    }
                }
            }
            CTX.with(|ctx| {
                if let Some(ctx) = ctx.borrow_mut().as_mut() {
                    for (page, usage) in classes
                        .difference(&ctx.registered)
                        .copied()
                        .collect::<Vec<_>>()
                    {
                        let r = RAWINPUTDEVICE {
                            usUsagePage: page,
                            usUsage: usage,
                            dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                            hwndTarget: hwnd,
                        };
                        if RegisterRawInputDevices(&r, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 {
                            ctx.registered.insert((page, usage));
                        }
                    }
                }
            });
        }
    }

    fn registered_keyboard() -> Result<Option<RAWINPUTDEVICE>, String> {
        unsafe {
            let mut count = 0;
            let size = size_of::<RAWINPUTDEVICE>() as u32;
            if GetRegisteredRawInputDevices(ptr::null_mut(), &mut count, size) == u32::MAX
                || count > 8192
            {
                return Err("ไม่สามารถตรวจสอบ Raw Keyboard เดิม".into());
            }
            if count == 0 {
                return Ok(None);
            }
            let mut data = vec![RAWINPUTDEVICE::default(); count as usize];
            let actual = GetRegisteredRawInputDevices(data.as_mut_ptr(), &mut count, size);
            if actual == u32::MAX {
                return Err("ไม่สามารถตรวจสอบ Raw Keyboard เดิม".into());
            }
            Ok(data
                .into_iter()
                .take(actual as usize)
                .find(|v| v.usUsagePage == 1 && v.usUsage == 6))
        }
    }
    fn configure_keyboard(hwnd: HWND, enable: bool) -> bool {
        unsafe {
            if enable {
                let old = match registered_keyboard() {
                    Ok(v) => v,
                    Err(_) => return false,
                };
                let registration = RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: 6,
                    dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                    hwndTarget: hwnd,
                };
                if RegisterRawInputDevices(&registration, 1, size_of::<RAWINPUTDEVICE>() as u32)
                    == 0
                {
                    return false;
                }
                CTX.with(|ctx| {
                    if let Some(ctx) = ctx.borrow_mut().as_mut() {
                        ctx.keyboard_previous = Some(old);
                    }
                });
                true
            } else {
                let previous = CTX.with(|ctx| {
                    ctx.borrow_mut().as_mut().and_then(|ctx| {
                        ctx.keyboard_names.clear();
                        ctx.keyboard_pressed.clear();
                        ctx.keyboard_previous.take()
                    })
                });
                if let Some(old) = previous {
                    if registered_keyboard()
                        .ok()
                        .flatten()
                        .is_some_and(|current| current.hwndTarget == hwnd)
                    {
                        // GetRegisteredRawInputDevices can omit RIDEV_DEVNOTIFY.
                        // Tao's keyboard registration requests device notifications,
                        // so reapply that flag when restoring its registration.
                        let registration = match old {
                            Some(mut previous) => {
                                previous.dwFlags |= RIDEV_DEVNOTIFY;
                                previous
                            }
                            None => RAWINPUTDEVICE {
                                usUsagePage: 1,
                                usUsage: 6,
                                dwFlags: RIDEV_REMOVE,
                                hwndTarget: ptr::null_mut(),
                            },
                        };
                        return RegisterRawInputDevices(
                            &registration,
                            1,
                            size_of::<RAWINPUTDEVICE>() as u32,
                        ) != 0;
                    }
                }
                true
            }
        }
    }
    fn device_token(handle: *mut c_void) -> Option<u32> {
        unsafe {
            let mut count = 0;
            GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, ptr::null_mut(), &mut count);
            if count == 0 || count > 8192 {
                return None;
            }
            let mut name = vec![0u16; count as usize + 1];
            let actual = GetRawInputDeviceInfoW(
                handle,
                RIDI_DEVICENAME,
                name.as_mut_ptr() as *mut c_void,
                &mut count,
            );
            if actual == u32::MAX || actual == 0 {
                return None;
            }
            Some(device_fingerprint(
                &name[..(actual as usize).min(name.len())],
            ))
        }
    }
    fn keyboard_input(handle: *mut c_void, keyboard: RAWKEYBOARD) {
        // Never treat input generated by our own macro playback as a hardware trigger.
        if keyboard.ExtraInformation == kutilities_automation::SYNTHETIC_INPUT_TAG as u32 {
            return;
        }
        let events = CTX.with(|ctx| {
            let mut slot = ctx.borrow_mut();
            let Some(ctx) = slot.as_mut() else {
                return Vec::new();
            };
            let device = handle as usize;
            let token = if let Some(token) = ctx.keyboard_names.get(&device) {
                *token
            } else {
                let Some(token) = device_token(handle) else {
                    return Vec::new();
                };
                ctx.keyboard_names.insert(device, token);
                token
            };
            let Some((button, down)) =
                keyboard_button(token, keyboard.MakeCode, keyboard.Flags, keyboard.VKey)
            else {
                return Vec::new();
            };
            let scan = button.usage;
            let id = (device, scan);
            if down {
                if ctx.keyboard_pressed.contains_key(&id) {
                    return Vec::new();
                }
                ctx.keyboard_pressed.insert(id, button);
                vec![HidEvent { button, down: true }]
            } else {
                ctx.keyboard_pressed
                    .remove(&id)
                    .map(|button| {
                        vec![HidEvent {
                            button,
                            down: false,
                        }]
                    })
                    .unwrap_or_default()
            }
        });
        broadcast(events);
    }
    fn input(handle: HRAWINPUT) {
        unsafe {
            let header = size_of::<RAWINPUTHEADER>() as u32;
            let mut len = 0;
            if GetRawInputData(handle, RID_INPUT, ptr::null_mut(), &mut len, header) == u32::MAX
                || len < header + 8
                || len > 1024 * 1024
            {
                return;
            }
            let mut buf = vec![0usize; (len as usize).div_ceil(size_of::<usize>())];
            if GetRawInputData(
                handle,
                RID_INPUT,
                buf.as_mut_ptr() as *mut c_void,
                &mut len,
                header,
            ) != len
            {
                return;
            }
            // RAWINPUT is a variable-sized union: a keyboard or short HID
            // report can be smaller than size_of::<RAWINPUT>(). Read only the
            // fields that are actually present, rather than forming an oversized reference.
            let base = buf.as_ptr() as *const u8;
            let raw_header = std::ptr::read_unaligned(base as *const RAWINPUTHEADER);
            if raw_header.hDevice.is_null() {
                return;
            }
            let data_offset = offset_of!(RAWINPUT, data);
            if raw_header.dwType == RIM_TYPEKEYBOARD {
                if (len as usize) < data_offset + size_of::<RAWKEYBOARD>() {
                    return;
                }
                let keyboard =
                    std::ptr::read_unaligned(base.add(data_offset) as *const RAWKEYBOARD);
                keyboard_input(raw_header.hDevice, keyboard);
                return;
            }
            if raw_header.dwType != RIM_TYPEHID || (len as usize) < data_offset + 8 {
                return;
            }
            let h = raw_header.hDevice;
            let report_size = std::ptr::read_unaligned(base.add(data_offset) as *const u32);
            let report_count = std::ptr::read_unaligned(base.add(data_offset + 4) as *const u32);
            let offset = data_offset + offset_of!(RAWHID, bRawData);
            let Some(range) = report_range(len as usize, offset, report_size, report_count) else {
                return;
            };
            let payload = std::slice::from_raw_parts(base.add(range.start), range.len());
            let mut pending = Vec::new();
            CTX.with(|ctx| {
                let mut ctx = ctx.borrow_mut();
                let Some(ctx) = ctx.as_mut() else { return };
                if !ctx.devices.contains_key(&(h as usize)) {
                    if let Some(d) = device(h) {
                        ctx.devices.insert(h as usize, d);
                    } else {
                        return;
                    }
                }
                let d = &ctx.devices[&(h as usize)];
                let mut changes = Vec::new();
                for report in payload.chunks_exact(report_size as usize) {
                    let mut usages = vec![USAGE_AND_PAGE::default(); d.max_buttons as usize];
                    let mut count = d.max_buttons;
                    if HidP_GetUsagesEx(
                        HidP_Input,
                        0,
                        usages.as_mut_ptr(),
                        &mut count,
                        d.preparsed.as_ptr() as isize,
                        report.as_ptr(),
                        report.len() as u32,
                    ) != HIDP_STATUS_SUCCESS
                    {
                        continue;
                    }
                    let buttons = usages
                        .iter()
                        .take(count as usize)
                        .filter(|v| v.Usage != 0)
                        .map(|v| HidButton {
                            vendor_id: d.vendor,
                            product_id: d.product,
                            collection_page: d.page,
                            collection_usage: d.usage,
                            usage_page: v.UsagePage,
                            usage: v.Usage,
                            device_id: None,
                            virtual_key: None,
                        })
                        .collect();
                    changes.push((if d.report_ids { report[0] } else { 0 }, buttons));
                }
                for (report, buttons) in changes {
                    pending.extend(ctx.reports.update(h as usize, report, buttons));
                }
            });
            broadcast(pending);
        }
    }
    unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_INPUT => input(l as HRAWINPUT),
            WM_INPUT_DEVICE_CHANGE => {
                if w == 2 {
                    let events = CTX.with(|ctx| {
                        ctx.borrow_mut()
                            .as_mut()
                            .map(|ctx| {
                                ctx.devices.remove(&(l as usize));
                                ctx.keyboard_names.remove(&(l as usize));
                                let mut events = ctx.reports.remove(l as usize);
                                ctx.keyboard_pressed.retain(|(device, _), button| {
                                    if *device == l as usize {
                                        events.push(HidEvent {
                                            button: *button,
                                            down: false,
                                        });
                                        false
                                    } else {
                                        true
                                    }
                                });
                                events
                            })
                            .unwrap_or_default()
                    });
                    broadcast(events);
                }
                register(hwnd);
            }
            _ => {}
        }
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    }
    fn run(
        subscribers: Subscribers,
        stop: Arc<AtomicBool>,
        keyboard_requested: Arc<AtomicBool>,
        keyboard_status: Arc<AtomicU8>,
        tx: mpsc::SyncSender<Result<(), String>>,
    ) {
        unsafe {
            let name: Vec<u16> = "KUtilitiesRawHidSink\0".encode_utf16().collect();
            let instance = GetModuleHandleW(ptr::null());
            let mut class = WNDCLASSW::default();
            class.hInstance = instance;
            class.lpszClassName = name.as_ptr();
            class.lpfnWndProc = Some(window);
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                0,
                name.as_ptr(),
                name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            if hwnd.is_null() {
                let _ = tx.send(Err(format!(
                    "ไม่สามารถสร้างหน้าต่าง Raw HID: {}",
                    std::io::Error::last_os_error()
                )));
                return;
            }
            CTX.with(|ctx| {
                *ctx.borrow_mut() = Some(Context {
                    subscribers,
                    devices: HashMap::new(),
                    reports: ReportStates::default(),
                    registered: HashSet::new(),
                    keyboard_previous: None,
                    keyboard_names: HashMap::new(),
                    keyboard_pressed: HashMap::new(),
                })
            });
            register(hwnd);
            if keyboard_requested.load(Ordering::Acquire) {
                keyboard_status.store(
                    if configure_keyboard(hwnd, true) { 1 } else { 2 },
                    Ordering::Release,
                );
            }
            let _ = tx.send(Ok(()));
            let mut msg = MSG::default();
            let mut refresh = Instant::now() + Duration::from_secs(3);
            while !stop.load(Ordering::Acquire) {
                let desired = keyboard_requested.load(Ordering::Acquire);
                let active = CTX.with(|ctx| {
                    ctx.borrow()
                        .as_ref()
                        .is_some_and(|c| c.keyboard_previous.is_some())
                });
                if desired && !active && keyboard_status.load(Ordering::Acquire) != 2 {
                    keyboard_status.store(
                        if configure_keyboard(hwnd, true) { 1 } else { 2 },
                        Ordering::Release,
                    );
                }
                if !desired && (active || keyboard_status.load(Ordering::Acquire) != 0) {
                    if active {
                        configure_keyboard(hwnd, false);
                    }
                    keyboard_status.store(0, Ordering::Release);
                }
                while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if Instant::now() >= refresh {
                    register(hwnd);
                    refresh = Instant::now() + Duration::from_secs(3);
                }
                thread::sleep(Duration::from_millis(10));
            }
            configure_keyboard(hwnd, false);
            keyboard_status.store(0, Ordering::Release);
            CTX.with(|ctx| {
                if let Some(ctx) = ctx.borrow_mut().take() {
                    for (page, usage) in ctx.registered {
                        let r = RAWINPUTDEVICE {
                            usUsagePage: page,
                            usUsage: usage,
                            dwFlags: RIDEV_REMOVE,
                            hwndTarget: ptr::null_mut(),
                        };
                        RegisterRawInputDevices(&r, 1, size_of::<RAWINPUTDEVICE>() as u32);
                    }
                }
            });
            DestroyWindow(hwnd);
            UnregisterClassW(name.as_ptr(), instance);
        }
    }
    #[cfg(test)]
    mod keyboard_registration_tests {
        use super::*;
        fn signature(value: Option<RAWINPUTDEVICE>) -> Option<(u16, u16, u32, usize)> {
            value.map(|v| (v.usUsagePage, v.usUsage, v.dwFlags, v.hwndTarget as usize))
        }
        #[test]
        fn restores_a_preexisting_keyboard_registration() {
            if std::env::var_os("KUTILITIES_TEST_RAW_HID").is_none() {
                return;
            }
            unsafe {
                let original = registered_keyboard().unwrap();
                let name: Vec<u16> = "STATIC\0".encode_utf16().collect();
                let instance = GetModuleHandleW(ptr::null());
                let hwnd = CreateWindowExW(
                    0,
                    name.as_ptr(),
                    name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    ptr::null_mut(),
                    instance,
                    ptr::null(),
                );
                assert!(!hwnd.is_null());
                let saved = RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: 6,
                    dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                    hwndTarget: hwnd,
                };
                assert_ne!(
                    RegisterRawInputDevices(&saved, 1, size_of::<RAWINPUTDEVICE>() as u32),
                    0
                );
                // Windows may normalize flags in GetRegisteredRawInputDevices.
                let expected = signature(registered_keyboard().unwrap());
                let subscription = subscribe(None, true, None).unwrap();
                assert_ne!(registered_keyboard().unwrap().unwrap().hwndTarget, hwnd);
                drop(subscription);
                assert_eq!(signature(registered_keyboard().unwrap()), expected);
                let restore = original.unwrap_or(RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: 6,
                    dwFlags: RIDEV_REMOVE,
                    hwndTarget: ptr::null_mut(),
                });
                assert_ne!(
                    RegisterRawInputDevices(&restore, 1, size_of::<RAWINPUTDEVICE>() as u32),
                    0
                );
                DestroyWindow(hwnd);
            }
        }
        #[test]
        fn keyboard_registration_is_restored_when_last_keyboard_subscriber_leaves() {
            if std::env::var_os("KUTILITIES_TEST_RAW_HID").is_none() {
                return;
            }
            let before = signature(registered_keyboard().unwrap());
            let hid = subscribe(None, false, None).unwrap();
            let keyboard = subscribe(None, true, None).unwrap();
            let during = registered_keyboard().unwrap().unwrap();
            assert_eq!((during.usUsagePage, during.usUsage), (1, 6));
            assert_ne!(during.dwFlags & RIDEV_INPUTSINK, 0);
            drop(keyboard);
            let until = Instant::now() + Duration::from_secs(3);
            while signature(registered_keyboard().unwrap()) != before && Instant::now() < until {
                thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(signature(registered_keyboard().unwrap()), before);
            drop(hid);
        }
    }
}
#[cfg(windows)]
pub(super) use windows::{HID_EVENT_MESSAGE, subscribe};

#[cfg(test)]
mod tests {
    use super::*;
    fn button(usage: u16) -> HidButton {
        HidButton {
            vendor_id: 1,
            product_id: 2,
            collection_page: 0xff00,
            collection_usage: 1,
            usage_page: 0xff00,
            usage,
            device_id: None,
            virtual_key: None,
        }
    }
    #[cfg(windows)]
    #[test]
    fn raw_hid_monitor_can_start_share_and_stop_without_hardware() {
        if std::env::var_os("KUTILITIES_TEST_RAW_HID").is_none() {
            return;
        }
        let first = super::subscribe(None, false, None).expect("start Raw HID");
        let second = super::subscribe(None, false, None).expect("share Raw HID");
        drop(first);
        drop(second);
        let restart = super::subscribe(None, false, None).expect("restart Raw HID");
        drop(restart);
    }
    #[test]
    fn malformed_hid_report_lengths_are_rejected() {
        assert_eq!(report_range(64, 32, 8, 4), Some(32..64));
        assert_eq!(report_range(63, 32, 8, 4), None);
        assert_eq!(report_range(64, 32, 0, 4), None);
        assert_eq!(report_range(usize::MAX, usize::MAX - 1, 8, 1), None);
        assert_eq!(report_range(64, 32, 8, 4097), None);
    }
    #[test]
    fn keyboard_scan_code_preserves_device_and_extended_flags() {
        let (left, down) = keyboard_button(42, 0x1d, 0, 0x11).unwrap();
        assert!(down);
        assert_eq!(left.usage, 0x1d);
        let (right, down) = keyboard_button(42, 0x1d, 3, 0x11).unwrap();
        assert!(!down);
        assert_eq!(right.usage, 0x11d);
        assert_ne!(left, right);
        assert_ne!(left, keyboard_button(43, 0x1d, 0, 0x11).unwrap().0);
        assert_eq!(left, keyboard_button(42, 0x1d, 0, 0xa2).unwrap().0);
        assert!(keyboard_button(42, 0xff, 0, 0x11).is_none());
        assert_eq!(
            device_fingerprint(&[65, 66, 0]),
            device_fingerprint(&[65, 66])
        );
    }
    #[test]
    fn duplicate_controls_across_reports_do_not_release_prematurely() {
        let mut state = ReportStates::default();
        let a = button(1);
        assert_eq!(state.update(1, 1, [a].into()).len(), 1);
        assert!(state.update(1, 2, [a].into()).is_empty());
        assert!(state.update(1, 1, BTreeSet::new()).is_empty());
        assert_eq!(
            state.remove(1),
            vec![HidEvent {
                button: a,
                down: false
            }]
        );
    }
    #[test]
    fn reports_emit_only_transitions_and_keep_report_ids_separate() {
        let mut state = ReportStates::default();
        let a = button(1);
        let b = button(2);
        assert_eq!(
            state.update(9, 1, [a].into()),
            vec![HidEvent {
                button: a,
                down: true
            }]
        );
        assert!(state.update(9, 1, [a].into()).is_empty());
        assert_eq!(
            state.update(9, 2, [b].into()),
            vec![HidEvent {
                button: b,
                down: true
            }]
        );
        assert_eq!(
            state.update(9, 1, BTreeSet::new()),
            vec![HidEvent {
                button: a,
                down: false
            }]
        );
        assert_eq!(
            state.remove(9),
            vec![HidEvent {
                button: b,
                down: false
            }]
        );
    }
}
