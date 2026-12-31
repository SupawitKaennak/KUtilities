# เครื่องมือ / Tools

| เมนู | การใช้งาน / Purpose | ข้อจำกัด / Notes |
| --- | --- | --- |
| Quick Launcher | เปิดแอปที่รองรับ คำนวณ และค้นหาไฟล์ / Open supported apps, calculate and search files | การค้นหาเริ่มจากโฟลเดอร์ที่เลือก / File search starts in the selected folder. |
| Clipboard | ประวัติข้อความและรูป / Text and image history | เก็บในเครื่องโดยไม่เข้ารหัส / Stored locally without encryption. |
| Screen Capture | เรียกเครื่องมือจับภาพ Windows / Open Windows screen capture | ขึ้นกับ Windows และสิทธิ์ของหน้าจอ / Depends on Windows and protected content. |
| Disk Management & File Tools | Disk Analyzer, cleanup และ recovery / Analyze, clean and recover | Cleanup ลบข้อมูลตามที่เลือก; WinFR ต้องมีสิทธิ์และไดรฟ์ปลายทางแยก / Cleanup deletes selected data; WinFR needs permissions and a different destination drive. |
| System Monitor | กราฟ CPU, RAM, ดิสก์, เครือข่ายและ GPU / Performance graphs | ตัวชี้วัดบางอย่างขึ้นกับไดรเวอร์และฮาร์ดแวร์ / Some counters depend on drivers and hardware. |
| RAM Cleanup | ดูหน่วยความจำและสั่งล้างที่รองรับ / Inspect memory and run supported cleanup actions | Windows ใช้ standby เป็น cache การล้างอาจทำให้ช้าลงและอาจต้องสิทธิ์ผู้ดูแล / Clearing caches can slow workloads and may need elevation. |
| Process Manager | ดูและจัดการ process ที่รองรับ / Inspect and manage supported processes | บาง process เข้าถึงหรือเปลี่ยนค่าไม่ได้ตามสิทธิ์ Windows / Windows permissions can restrict actions. |
| Window Manager | เลือก layout และบันทึก workspace / Select layouts and save a workspace | การคืนตำแหน่งขึ้นกับหน้าต่างและจอที่ยังพร้อมใช้งาน / Restoration depends on available windows and displays. |
| OCR & Translate | วางหรือจับภาพ อ่านข้อความ และแปลแบบภาพหรือ overlay / OCR and translate images or a screen region | PaddleOCR และ SDXL ต้องดาวน์โหลดแยก; การแปลออนไลน์ส่งข้อความไปยังบริการที่เลือก / Models are separate downloads; online translation transmits text. |
| Universal File Converter | แปลงภาพ เสียง วิดีโอ และเอกสาร / Convert supported images, audio, video and documents | รูปแบบที่ใช้ได้ขึ้นกับ FFmpeg หรือ LibreOffice ที่ติดตั้ง / Supported formats depend on installed engines. |
| Macro Recorder | Keyboard patterns, บันทึกเมาส์ และ auto clicker / Keyboard patterns, mouse recording and auto clicker | Input simulation อาจถูกจำกัดโดยสิทธิ์หรือโปรแกรมปลายทาง / Target applications and privileges may limit simulated input. |
| Network Tools | DNS, ping, traceroute, TCP/TLS, adapters และ firewall / Network diagnostics and firewall controls | เปลี่ยน firewall ต้องสิทธิ์ผู้ดูแล; ผลตรวจไม่ใช่การรับประกันความปลอดภัย / Firewall changes require elevation; diagnostics are not a security guarantee. |
| AI Assistant | ใช้ Ollama หรือบริการที่รองรับ / Use local Ollama or a supported cloud provider | ผู้ให้บริการออนไลน์ได้รับข้อความและอาจคิดค่าบริการ / Cloud providers receive prompts and may charge fees. |

Popup Toolbar เปิดเครื่องมือจากวงล้อและแสดงสถานะงานที่รองรับ ปุ่มหยุดของแต่ละเครื่องมือแยกกัน งานบางประเภททำต่อได้หลังปิดหน้าเมนู แต่การออกจากโปรแกรมพยายามหยุดงานที่จัดการโดย KUtilities

The Popup Toolbar opens tools from a wheel and displays supported background activity. Stop controls are per tool. Some work continues after its panel closes; quitting attempts to stop jobs managed by KUtilities.

ดู [third-party notices](../THIRD_PARTY_NOTICES.md) และเงื่อนไขของบริการหรือโมเดลที่เลือก / See the [third-party notices](../THIRD_PARTY_NOTICES.md) and the selected provider's or model's terms.

### Macro shortcut detection

Use **Detect input**, press the desired keys together or scroll, then review and confirm. KUtilities pauses its Macro shortcuts while capturing, keeps the candidate only in memory, and stops listening after 30 seconds. Existing keyboard and mouse shortcuts and Keyboard JSON files remain compatible. Use **Detect HID Mouse / Keyboard** for button usages exposed by Windows HID collections or a physical key from a particular keyboard, then optionally combine the result with keyboard or mouse keys. Raw keyboard bindings use the device path fingerprint and scan code; reconnecting or changing drivers can change the device identity and require recapturing it. Raw keyboard input is observed only while its detection or a matching shortcut is active, and typed text is never stored. This detects button usages, not arbitrary proprietary reports or analog values. Non-keyboard HID devices of the same model and collection are not distinguished individually; duplicate keyboard events emitted by device software may also trigger separately. Mouse software that emits standard Windows input can instead use Detect input.

กด **ตรวจจับปุ่ม** แล้วกดชุดปุ่มพร้อมกันหรือหมุนล้อ ตรวจสอบผลและยืนยัน โปรแกรมพักปุ่มลัด Macro ระหว่างตรวจจับ เก็บผลชั่วคราวในหน่วยความจำ และหยุดตรวจจับหลัง 30 วินาที รองรับการตั้งค่าและไฟล์ Keyboard JSON รุ่นเดิม กด **ตรวจจับ HID เมาส์ / คีย์บอร์ด** เพื่อเลือกปุ่มที่ Windows เปิดเผยเป็น HID button usage หรือเลือกปุ่มจากคีย์บอร์ดเครื่องใดเครื่องหนึ่ง แล้วเพิ่มปุ่มคีย์บอร์ดหรือเมาส์ร่วมได้ ระบบระบุคีย์บอร์ดด้วยรหัสย่อของ device path และ scan code เมื่อเปลี่ยนไดรเวอร์หรือเชื่อมต่อใหม่อาจต้องตั้งปุ่มอีกครั้ง ระบบรับ Raw Keyboard เฉพาะระหว่างตรวจจับหรือเมื่อมี Shortcut ที่ใช้ และไม่เก็บข้อความที่พิมพ์ รองรับ button usage เท่านั้น ไม่รวมรายงานเฉพาะผู้ผลิตหรือค่าอนาล็อกทั่วไป และยังแยกอุปกรณ์ HID ที่ไม่ใช่คีย์บอร์ดรุ่นเดียวกันที่มี collection ตรงกันไม่ได้ หากอุปกรณ์ส่งปุ่มเดียวกันเป็นคีย์บอร์ดด้วย อาจเกิดเหตุการณ์แยกกัน ให้หลีกเลี่ยงการผูกปุ่มเดียวกันซ้ำ
