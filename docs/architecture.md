# สถาปัตยกรรม / Architecture

KUtilities เป็น Windows desktop application ที่ใช้ React/TypeScript สำหรับ UI, Tauri สำหรับหน้าต่างและ IPC และ Rust workspace สำหรับงานระบบ โมดูลช่วยจำกัดขอบเขตการเปลี่ยนแปลง แต่ไม่สามารถรับประกันได้ว่าแก้ส่วนหนึ่งแล้วจะไม่มีผลต่อส่วนอื่น: IPC, CSS ร่วม, background jobs และ Windows APIs ยังเป็นสัญญาที่ต้องทดสอบร่วมกัน

## โครงสร้าง / Module boundaries

- `apps/desktop/src/features/<tool>/`: UI, state และ logic เฉพาะเครื่องมือ แต่ละ feature ห้าม import feature อื่นหรือ `app/` โดยตรง
- `apps/desktop/src/shared/`: contracts, runtime, background, cache, preferences และ UI ที่ใช้ร่วมกัน ห้ามพึ่ง `features/` หรือ `app/`
- `apps/desktop/src/app/`: composition root ของ UI, navigation, Popup Toolbar และ `ToolContent.tsx` ซึ่งเชื่อม feature เข้ากับ shell
- `apps/desktop/src/shared/contracts/tool-definitions.ts`: ID, ชื่อ, activity และ stop targets กลางของเครื่องมือ คำสั่ง native และรูปแบบข้อมูลที่ส่งผ่าน Tauri เป็นสัญญาข้ามภาษา
- `apps/desktop/src/styles/index.ts`: ลำดับโหลด CSS ส่วนสไตล์เฉพาะอยู่กับ feature; การเปลี่ยนสไตล์ร่วมอาจกระทบหลายหน้า
- `apps/desktop/src-tauri/src/application.rs`: สร้าง state และลงทะเบียน IPC; `main.rs` เป็น entry point และ `package_check.rs` ตรวจแพ็กเกจ
- `apps/desktop/src-tauri/src/utilities/`, `storage/`, `disk.rs`, `monitor.rs`: adapters ระหว่าง Tauri กับ engine แต่ละโดเมน
- `crates/`: Rust engines แยกตามความรับผิดชอบ ตัวอย่าง `automation` แยก event/pattern model และ Windows input adapter; `file-tools` แยก scan, search และ cleanup

`apps/desktop/tests/architecture.test.mjs` ตรวจ static import/export, dynamic import และ require แบบ relative สำหรับขอบเขต frontend ข้างต้น ส่วน `scripts/check-rust-boundaries.py` ตรวจให้ tool crates พึ่งเฉพาะ shared workspace crates การตรวจเหล่านี้ไม่ได้พิสูจน์ความเป็นอิสระของ shared state, IPC หรือ CSS

## Lifecycle และข้อมูล / Lifecycle and data

1. Shell เปิด feature และสร้าง session ผ่าน `shared/runtime/tool-gate.ts` เพื่อปฏิเสธคำสั่งจากหน้าที่ปิดแล้ว การปิดหน้าไม่จำเป็นต้องหยุดงานที่รองรับ background
2. งานเบื้องหลังรายงานสถานะผ่าน native `background_status`; ปุ่มหยุดใช้ stop targets จาก tool definitions และแจ้ง feature ที่เกี่ยวข้อง การออกโปรแกรมพยายามหยุดทุก target แม้บางคำสั่งล้มเหลว และแสดงข้อผิดพลาดแทนการรายงานว่าสำเร็จทั้งหมด
3. `SessionCache` มีขนาดและอายุจำกัด เก็บเฉพาะข้อมูลชั่วคราวใน session ไม่ใช่ที่เก็บไฟล์หรือ active job; API keys อยู่ใน Windows Credential Manager และ clipboard history ไม่เข้ารหัส
4. Macro recording, playback และการแก้ไข events ใช้ mode ร่วมเพื่อไม่ให้แก้ข้อมูลระหว่างงาน; input simulation และ timer อยู่ใน `crates/automation/src/platform.rs`
5. Disk Analyzer สแกนแบบ background และแบ่งหน้า; การยกเลิกและ worker failure ต้องส่งสถานะสิ้นสุดเสมอ ผลสแกนอาจเป็นข้อมูลบางส่วนหรือเก่าได้
6. Network multi-ping จำกัดจำนวนปลายทางและ worker พร้อมรักษาลำดับผล; ไม่ถือว่าการตอบ ping เป็นหลักฐานความปลอดภัยของระบบ

## เพิ่มหรือแก้เครื่องมือ / Adding or changing a tool

1. สร้าง feature และ state เฉพาะใน `features/<tool>`; เพิ่ม shared contract เฉพาะเมื่อมีผู้ใช้หลายส่วนจริง
2. เพิ่ม metadata, icon และ adapter ใน `tool-definitions.ts`, `tool-catalog.ts` และ `ToolContent.tsx`; กำหนด background activity และ stop target หากมี
3. แยก Rust engine ออกจาก Tauri adapter และลงทะเบียน IPC ใน `application.rs`; อย่าเปลี่ยนชื่อ command หรือ JSON fields โดยไม่อัปเดตผู้เรียกและ compatibility tests
4. เพิ่ม CSS และคำแปลในตำแหน่งที่เกี่ยวข้อง ตรวจทั้งธีม/ภาษา และทดสอบการปิดเมนูระหว่างงานเมื่อเกี่ยวข้อง
5. รันชุดทดสอบและตรวจ dependency inventory ตาม [CONTRIBUTING](../CONTRIBUTING.md) รวมถึงทดสอบ Windows UI สำหรับงานที่เกี่ยวกับหน้าต่าง, input หรือ native integration

## ข้อจำกัดของการตรวจ / Verification limits

CI ทดสอบ frontend และ Rust workspace และตรวจแพ็กเกจ Windows ที่แตก ZIP แล้ว แต่ OCR smoke tests ที่ใช้โมเดลจริงต้องติดตั้งโมเดลและเตรียมภาพตัวอย่างเพิ่ม การทดสอบ GPU, privilege, หลายจอ, external services และ workload ขนาดใหญ่ต้องทดสอบในสภาพแวดล้อมเป้าหมาย ไม่มี benchmark ที่รับประกันความเร็วหรือ RAM สูงสุดสำหรับทุกเครื่อง

## English overview

The desktop shell composes independently organized features. Features and shared code must not import `app/`, and features must not directly import other features. Rust engines live in `crates/`; Tauri adapters own platform integration and register IPC in `application.rs`. Stable command names, serialized fields, shared CSS and background state remain cross-module contracts.

Closing a tool invalidates its foreground session but supported background jobs can continue. Each job has its own stop target. The bounded session cache is not persistent storage. Macro operations are serialized by their mode; disk scan failures terminate with a reported error; multi-ping has at most four concurrent workers and preserves result order.

For changes, update the tool catalog and adapter when required, preserve IPC/JSON compatibility, and run the checks in [CONTRIBUTING](../CONTRIBUTING.md). CI cannot cover every Windows version, multi-monitor configuration, GPU, elevated operation, optional downloaded model or external service. Profile representative workloads before claiming performance improvements.
