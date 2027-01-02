# Native Iced preview / รุ่นทดลอง Iced

This Rust-only Windows interface is being migrated from the original desktop application. It is a preview: feature and visual parity, accessibility, and real-device integration still need verification. Keep the existing release until migration is complete.

หน้าต่าง Windows รุ่น Rust/Iced นี้ยังอยู่ระหว่างย้ายระบบจากรุ่นเดิม ฟังก์ชัน หน้าตา การเข้าถึง และการทำงานกับอุปกรณ์จริงยังต้องตรวจสอบ จึงยังไม่ควรใช้แทนรุ่นเดิมโดยถือว่าย้ายครบแล้ว

## Build and test / สร้างและทดสอบ

```powershell
cargo run -p kutilities-native --release
cargo test -p kutilities-native --locked
```

The application uses shared services from `crates/*`. The native shell includes views for the tools listed in [Tools](../../docs/tools.md), but the existence of a view does not imply complete parity. Windows permissions, installed dependencies, models and hardware can limit individual operations. Advanced Process Manager rules remain unfinished. Test the affected feature before shipping changes.

รุ่นนี้ใช้บริการร่วมจาก `crates/*` และมีหน้าเครื่องมือตาม [รายการเครื่องมือ](../../docs/tools.md) แต่การมีหน้าเมนูไม่ได้หมายความว่าฟังก์ชันตรงกับรุ่นเดิมทั้งหมด สิทธิ์ Windows โปรแกรมเสริม โมเดล และฮาร์ดแวร์อาจจำกัดการใช้งาน กฎขั้นสูงของ Process Manager ยังทำไม่ครบ ควรทดสอบเครื่องมือที่แก้ก่อนเผยแพร่

The Popup Toolbar uses a shaped input window and a separate per-pixel-alpha visual layer where supported; it falls back to region rendering if the visual layer cannot be created. Its layout, transparency, dragging, pinning and multiple-monitor behavior still need visual checks on real Windows displays.

Popup Toolbar ใช้หน้าต่างรับอินพุตร่วมกับชั้นภาพโปร่งใสรายพิกเซลเมื่อ Windows รองรับ และกลับไปใช้ขอบแบบเดิมเมื่อสร้างชั้นภาพไม่ได้ ยังต้องตรวจหน้าตา ความโปร่งใส การลาก การปักหมุด และการทำงานหลายจอบนเครื่องจริง

Macro shortcuts can remain active after closing their panel. Keyboard patterns and mouse recordings can be exported and imported as JSON; pattern settings are not automatically restored after restarting. HID availability depends on what each device exposes to Windows.

ปุ่มลัด Macro อาจยังทำงานหลังปิดหน้าเมนู สามารถบันทึกและนำเข้า Keyboard Pattern และ Mouse Pattern เป็น JSON แต่การตั้งค่า Pattern ยังไม่คืนอัตโนมัติหลังเปิดโปรแกรมใหม่ การรองรับ HID ขึ้นอยู่กับข้อมูลที่อุปกรณ์ส่งให้ Windows

## Code boundaries / โครงสร้าง

- `src/app.rs`: application state, navigation and window lifecycle.
- `src/features/`: feature views and state; shared platform operations belong in `crates/*`.
- `src/ui/`: shared presentation styles; `src/wheel/` contains the Windows visual layer.
- Validate behavior, privilege handling, accessibility and resource use against the original before removing the old application or changing release workflows.

Third-party dependencies and credits are listed in [THIRD_PARTY_DEPENDENCIES.md](../../THIRD_PARTY_DEPENDENCIES.md) and [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
