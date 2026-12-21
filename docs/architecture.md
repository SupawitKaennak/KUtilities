# โครงสร้าง KUtilities

## Desktop frontend

- `apps/desktop/src/features/<ชื่อเครื่องมือ>/` เก็บหน้าจอ state และ logic ของแต่ละเครื่องมือ เช่น `clipboard`, `automation`, `storage`, `converter` และ `window-manager` เครื่องมือภายในโฟลเดอร์เดียวกันสามารถใช้โค้ดร่วมกันได้
- `apps/desktop/src/app/` ดูแลหน้าหลัก toolbar หน้าต่าง popup และตัวเชื่อม props ไปยังเครื่องมือ (`ToolContent.tsx`)
- `apps/desktop/src/shared/` เก็บบริการที่ใช้ร่วมกัน ได้แก่ runtime และการเรียก Tauri, background status, preferences, UI และสัญญาข้อมูลของเครื่องมือ โค้ดส่วนนี้ไม่ควร import จาก feature
- `apps/desktop/src/shared/contracts/tool-definitions.ts` เป็นรายการ metadata กลางของเมนู รวมถึงชื่อ กิจกรรมเบื้องหลัง และเป้าหมายการหยุด ส่วน `app/tool-catalog.ts` จับคู่ชื่อไอคอนกับ component
- `apps/desktop/src/shared/preferences/locales/` แยกคำแปลภาษาอังกฤษตามเครื่องมือและคำที่ใช้ร่วมกัน `translations.ts` รวมคำแปลให้ระบบภาษาเดิม
- `apps/desktop/src/styles/index.ts` กำหนดลำดับโหลด CSS ส่วนไฟล์สไตล์อยู่กับ feature หรือส่วนกลางตามหน้าที่ **ลำดับยังสำคัญ** เพราะมีสไตล์และ theme บางส่วนที่ใช้ร่วมกัน

## Rust และ Tauri

`apps/desktop/src-tauri/src/main.rs` สร้าง state และลงทะเบียน Tauri commands เป็นหลัก ส่วนคำสั่งถูกจัดตามโดเมน เช่น `utilities/clipboard.rs`, `utilities/automation.rs`, `utilities/ocr.rs`, `utilities/converter.rs`, `storage/`, `disk.rs`, `monitor.rs` และ `background.rs` โค้ดหลักที่นำกลับไปใช้ซ้ำอยู่ใน Rust workspace ภายใต้ `crates/`

ชื่อ Tauri command และรูปแบบข้อมูลเป็นสัญญาระหว่าง frontend กับ Rust หากเปลี่ยนต้องปรับทั้งสองฝั่งและตรวจการทำงานเบื้องหลังด้วย โดยเฉพาะงานที่ยังทำงานหลังปิด popup ปุ่มลัด และการหยุดงาน

## เพิ่มหรือปรับเครื่องมือ

1. เพิ่มหน้าจอและ state เฉพาะเครื่องมือใน `features/<ชื่อ>/` และใช้ `shared/` เฉพาะสิ่งที่เป็นส่วนกลางจริง
2. เพิ่ม metadata ใน `tool-definitions.ts`, ไอคอนใน `app/tool-catalog.ts` หากจำเป็น และเชื่อม component ผ่าน `app/ToolContent.tsx`
3. หากมีงานเบื้องหลัง ให้กำหนด activity และ stop target ใน metadata แล้วเชื่อมการหยุดกับ Rust และ background status ให้ตรงกัน
4. เพิ่มคำสั่ง native ในโมดูลที่เหมาะสมและลงทะเบียนใน `main.rs`; เพิ่ม CSS ใน `styles/index.ts` และคำแปลใน locale ที่เกี่ยวข้อง
5. รัน `npm test`, `npm run build` จาก `apps/desktop` และ `cargo test --workspace` จากรากโปรเจกต์

การแยกโมดูลลดการพึ่งพากัน แต่ไม่รับประกันว่าเปลี่ยนส่วนหนึ่งจะไม่มีผลต่อส่วนอื่นเสมอไป: runtime, CSS กลาง, ชื่อ commands, state เบื้องหลัง และ Windows APIs ยังคงเป็นจุดร่วม จึงควรทดสอบสัญญาและเส้นทางใช้งานที่เกี่ยวข้องทุกครั้ง การทดสอบ frontend มีการตรวจหาการ import ข้าม feature โดยตรงเพื่อช่วยรักษาขอบเขตนี้
