# KUtilities

ชุดเครื่องมือ Windows ที่สร้างด้วย Rust, Tauri 2, React และ TypeScript

## เริ่มใช้งาน

เปิด `target/release/kutilities-desktop.exe` และเก็บโฟลเดอร์ `target/release/models` ไว้ข้างไฟล์โปรแกรม ต้องใช้ Windows 10/11 และ Microsoft Edge WebView2 Runtime

เลือกเครื่องมือจากหน้าหลักหรือแถบขนาดเล็ก งานที่รองรับทำงานต่อเมื่อปิดหน้าเมนูได้ โดยแสดงสถานะและปุ่มหยุดแยกตามเครื่องมือ ภายในเมนูจะแสดงโปรแกรมที่ต้องใช้และปุ่มดาวน์โหลด/ติดตั้งจากแหล่งทางการ ต้องมี Windows Package Manager (App Installer) สำหรับโปรแกรมส่วนใหญ่ Windows อาจขอสิทธิ์หรือการยืนยันเพิ่มเติม ส่วนไดรเวอร์ NVIDIA ต้องเลือกและติดตั้งผ่าน NVIDIA App ตามรุ่นอุปกรณ์

- **OCR & Translate:** วางภาพด้วย Ctrl+V เลือกภาพหรือจับภาพหน้าจอ เลือกภาษา OCR แล้วแก้คำแปลก่อนบันทึก PaddleOCR ONNX ทำงานในเครื่อง ส่วนข้อความที่แปลจะส่งไป Google Translate ซึ่งอาจจำกัดคำขอหรือเปลี่ยนวิธีให้บริการ
- **SDXL Inpainting:** ติดตั้ง Python และ runtime แล้วดาวน์โหลดโมเดลจากหน้า OCR ก่อนกดลบข้อความ ใช้ NVIDIA CUDA และพื้นที่หลาย GB ภาพใหญ่จะถูกย่อระหว่างประมวลผล ตำแหน่ง สี ขอบ และพื้นหลังเป็นค่าประมาณ ผลการเติมภาพอาจไม่ตรงต้นฉบับ
- **File Recovery:** กู้ไฟล์ที่ลบถาวรด้วย Windows File Recovery โดยใช้สิทธิ์ผู้ดูแลและเลือกไดรฟ์ปลายทางคนละไดรฟ์ การกู้ไม่รับประกันผล
- **Universal File Converter:** ใช้ FFmpeg สำหรับภาพ/เสียง/วิดีโอ และ LibreOffice สำหรับเอกสาร
- **AI Assistant:** เปิดเมนู AI Assistant เลือก Ollama ในเครื่อง หรือ OpenAI, Gemini และ OpenRouter แล้วใส่ API key เพื่อโหลดรายชื่อโมเดลอัตโนมัติ หรือระบุ model ID เอง ข้อความที่พิมพ์และชื่อเมนูจะถูกส่งเมื่อกดส่ง บริการออนไลน์อาจมีค่าใช้จ่าย API key บันทึกใน Windows Credential Manager ของผู้ใช้ ส่วนบทสนทนาเก็บในหน่วยความจำจนปิดโปรแกรม
- **Clipboard:** ประวัติคลิปบอร์ดเก็บในเครื่องโดยไม่ได้เข้ารหัส

## พัฒนาและทดสอบ

ต้องมี Rust MSVC, Microsoft C++ Build Tools / Windows SDK, Node.js และ npm

```powershell
cd apps/desktop
npm ci
npm run tauri dev
npm test
npm run tauri build -- --no-bundle
```

ไฟล์ release อยู่ใน `target/release` ของรากโปรเจกต์ ดู [สถาปัตยกรรม](docs/architecture.md) สำหรับโครงสร้างโมดูล และรัน `cargo test --workspace` เพื่อทดสอบ Rust

## เครดิตและไลเซนส์

ดู [Third-party credits and licenses](THIRD_PARTY_NOTICES.md) และ [dependency inventory](THIRD_PARTY_DEPENDENCIES.md) เครดิตและไลเซนส์หลักสามารถเปิดดูได้จากหน้าหลักของโปรแกรม โมเดลและโปรแกรมที่ดาวน์โหลดมีเงื่อนไขของผู้พัฒนาแต่ละราย
