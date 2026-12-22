# KUtilities

ชุดเครื่องมือ Windows ที่สร้างด้วย Rust, Tauri 2, React และ TypeScript

## เริ่มใช้งาน

แตกไฟล์ `KUtilities-windows-x64.zip` แล้วเปิด `KUtilities/kutilities-desktop.exe` โดยเก็บ DLL และโฟลเดอร์ `models` ไว้ข้างโปรแกรม ต้องใช้ Windows 10/11 แบบ 64 บิตและ Microsoft Edge WebView2 Runtime แพ็กเกจมี PaddleOCR พร้อมใช้งาน ส่วน SDXL และเครื่องมือภายนอกติดตั้งได้จากเมนูของโปรแกรม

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
npm run tauri build -- --no-bundle -- --locked
cd ../..
./scripts/package-release.ps1
```

แพ็กเกจที่ตรวจสอบแล้วและไฟล์ SHA-256 อยู่ใน `target/release` ของรากโปรเจกต์ สคริปต์ใช้ Visual C++ Build Tools พร้อม x64 redistributable และดาวน์โหลดโมเดล PaddleOCR ที่ผ่าน checksum เมื่อยังไม่มีในเครื่อง ไฟล์ SDXL และข้อมูลส่วนตัวจะไม่ถูกนำไปใส่ในแพ็กเกจ ดู [สถาปัตยกรรม](docs/architecture.md) และรัน `cargo test --workspace --locked` เพื่อทดสอบ Rust

GitHub Actions จะทดสอบและ build บน Windows เมื่อ push, เปิด pull request หรือสั่งด้วยตนเอง ดาวน์โหลด `KUtilities-Windows-x64` จากหน้า Actions ของ workflow run แล้วแตก artifact เพื่อเปิดไฟล์ ZIP ของโปรแกรม Workflow ไม่เผยแพร่ GitHub Release โดยอัตโนมัติ

## เครดิตและไลเซนส์

ดู [Third-party credits and licenses](THIRD_PARTY_NOTICES.md) และ [dependency inventory](THIRD_PARTY_DEPENDENCIES.md) เครดิตและไลเซนส์หลักสามารถเปิดดูได้จากหน้าหลักของโปรแกรม โมเดลและโปรแกรมที่ดาวน์โหลดมีเงื่อนไขของผู้พัฒนาแต่ละราย
