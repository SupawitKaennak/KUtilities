# KUtilities

<p align="center">
  <img src="https://github.com/user-attachments/assets/76b7fff0-1028-42f6-8605-b0b417a91038" alt="KTranslator application banner" width="100%">
</p>

ชุดเครื่องมือ Windows ที่สร้างด้วย Rust, Tauri 2, React และ TypeScript

## เริ่มใช้งาน

แตกไฟล์ `KUtilities-windows-x64.zip` แล้วเปิด `kutilities-desktop.exe` โดยเก็บ DLL ไว้ข้างโปรแกรม ต้องใช้ Windows 10/11 แบบ 64 บิตและ Microsoft Edge WebView2 Runtime ดาวน์โหลดโมเดล PaddleOCR, SDXL และเครื่องมือภายนอกได้จากเมนูของโปรแกรม

เลือกเครื่องมือจากหน้าหลักหรือแถบขนาดเล็ก งานที่รองรับทำงานต่อเมื่อปิดหน้าเมนูได้ โดยแสดงสถานะและปุ่มหยุดแยกตามเครื่องมือ ภายในเมนูจะแสดงโปรแกรมที่ต้องใช้และปุ่มดาวน์โหลด/ติดตั้งจากแหล่งทางการ ต้องมี Windows Package Manager (App Installer) สำหรับโปรแกรมส่วนใหญ่ Windows อาจขอสิทธิ์หรือการยืนยันเพิ่มเติม ส่วนไดรเวอร์ NVIDIA ต้องเลือกและติดตั้งผ่าน NVIDIA App ตามรุ่นอุปกรณ์

เมื่อย่อหน้าต่าง โปรแกรมจะอยู่ใน system tray คลิกไอคอนเพื่อเปิดกลับ หรือคลิกขวาเพื่อเปิดและออกจากโปรแกรม

- **OCR & Translate:** วางภาพ เลือกไฟล์หรือจับภาพหน้าจอเพื่ออ่านด้วย PaddleOCR ในเครื่อง แล้วเลือก Google Translate, Ollama, OpenAI, Gemini, Groq, OpenRouter หรือ API ที่เข้ากันได้เพื่อแปล ข้อความจะถูกส่งไปยังบริการที่เลือกและอาจมีค่าใช้จ่าย ส่วน API key เก็บใน Windows Credential Manager; custom API ใช้ HTTPS หรือ HTTP เฉพาะ loopback
- **SDXL Inpainting:** ติดตั้ง Python และ runtime แล้วดาวน์โหลดโมเดลจากหน้า OCR ก่อนกดลบข้อความ ใช้ NVIDIA CUDA และพื้นที่หลาย GB ภาพใหญ่จะถูกย่อระหว่างประมวลผล ตำแหน่ง สี ขอบ และพื้นหลังเป็นค่าประมาณ ผลการเติมภาพอาจไม่ตรงต้นฉบับ
- **Disk Management & File Tools:** รวม Disk Analyzer, Disk Cleanup และ File Recovery ไว้ในเมนูเดียว การกู้ไฟล์ที่ลบถาวรใช้ Windows File Recovery พร้อมสิทธิ์ผู้ดูแลและไดรฟ์ปลายทางคนละไดรฟ์ โดยไม่รับประกันผล
- **Network Tools:** ตรวจ MAC address, DNS, ping หลายปลายทาง, traceroute, TCP และใบรับรอง TLS พร้อมดูสถานะ Firewall จัดการแต่ละโปรไฟล์และกฎโปรแกรมที่สร้างโดย KUtilities การเปลี่ยน Firewall ต้องได้รับสิทธิ์ผู้ดูแล
- **Universal File Converter:** ใช้ FFmpeg สำหรับภาพ/เสียง/วิดีโอ และ LibreOffice สำหรับเอกสาร
- **AI Assistant:** เปิดเมนู AI Assistant เลือก Ollama ในเครื่อง หรือ OpenAI, Gemini และ OpenRouter แล้วใส่ API key เพื่อโหลดรายชื่อโมเดลอัตโนมัติ หรือระบุ model ID เอง ข้อความที่พิมพ์และชื่อเมนูจะถูกส่งเมื่อกดส่ง บริการออนไลน์อาจมีค่าใช้จ่าย API key บันทึกใน Windows Credential Manager ของผู้ใช้ ส่วนบทสนทนาเก็บในหน่วยความจำจนปิดโปรแกรม
- **Clipboard:** ประวัติคลิปบอร์ดเก็บในเครื่องโดยไม่ได้เข้ารหัส

## พัฒนาและทดสอบ

ต้องมี Rust stable (MSVC; โปรเจกต์ใช้ Rust edition 2024), Microsoft C++ Build Tools / Windows SDK, Node.js และ npm

หากต้องการเปลี่ยนไอคอน ให้วางภาพ PNG สี่เหลี่ยมจัตุรัสขนาด 512 × 512 พิกเซลขึ้นไป (แนะนำ 1024 × 1024) ที่ `apps/desktop/assets/app-icon.png` การ build จะสร้างไฟล์ไอคอน Windows และไอคอน tray จากภาพนี้โดยอัตโนมัติ หรือสั่ง `npm run icons` ใน `apps/desktop` เพื่อสร้างไอคอนอย่างเดียว ไอคอนที่มีอยู่เป็นภาพเริ่มต้นของโปรเจกต์

```powershell
cd apps/desktop
npm ci
npm run tauri dev
npm test
npm run tauri build -- --no-bundle -- --locked
cd ../..
./scripts/package-release.ps1
```

แพ็กเกจที่ตรวจสอบแล้วอยู่ใน `target/release` ของรากโปรเจกต์ สคริปต์ใช้ Visual C++ Build Tools พร้อม x64 redistributable และรวมรายการ checksum ภายใน ZIP โดยไม่รวมโมเดล AI หรือข้อมูลส่วนตัว ดู [สถาปัตยกรรม](docs/architecture.md) และรัน `cargo test --workspace --locked` เพื่อทดสอบ Rust

GitHub Actions จะทดสอบและ build บน Windows เมื่อ push, เปิด pull request หรือสั่งด้วยตนเอง โดยอ่านเวอร์ชันจาก `[workspace.package]` ใน `Cargo.toml` แล้วซิงก์เวอร์ชันสำหรับ build อัตโนมัติ ดาวน์โหลด `KUtilities-v<version>-Windows-x64` จากหน้า Actions ของ workflow run แล้วแตก ZIP ครั้งเดียวเพื่อเปิดโปรแกรม Workflow ไม่เผยแพร่ GitHub Release โดยอัตโนมัติ หากต้องการซิงก์ไฟล์เวอร์ชันในเครื่องด้วย ให้รัน `node scripts/sync-version.mjs` จากรากโปรเจกต์

## เครดิตและไลเซนส์

ดู [Third-party credits and licenses](THIRD_PARTY_NOTICES.md) และ [dependency inventory](THIRD_PARTY_DEPENDENCIES.md) เครดิตและไลเซนส์หลักสามารถเปิดดูได้จากหน้าหลักของโปรแกรม โมเดลและโปรแกรมที่ดาวน์โหลดมีเงื่อนไขของผู้พัฒนาแต่ละราย
