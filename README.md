# KUtilities

[ไทย](#thai) | [English](#english)

ชุดเครื่องมือ Windows ที่สร้างด้วย Rust, Tauri 2, React และ TypeScript
<p align="center">
  <img src="https://github.com/user-attachments/assets/76b7fff0-1028-42f6-8605-b0b417a91038" alt="KUtilities application banner" width="35%">
</p>

<a id="thai"></a>

## ภาษาไทย

### เริ่มใช้งาน

แตกไฟล์ `KUtilities-windows-x64.zip` แล้วเปิด `kutilities-desktop.exe` โดยเก็บ DLL ไว้ข้างโปรแกรม ต้องใช้ Windows 10/11 แบบ 64 บิตและ Microsoft Edge WebView2 Runtime ดาวน์โหลดโมเดล PaddleOCR, SDXL และเครื่องมือภายนอกได้จากเมนูของโปรแกรม คำสั่งที่ต้องใช้สิทธิ์ผู้ดูแลจะแสดงคำแนะนำในเมนู โดยบางคำสั่งขออนุมัติผ่าน Windows UAC

เลือกเครื่องมือจากหน้าหลักหรือ Popup Toolbar งานที่รองรับทำงานต่อเมื่อปิดหน้าเมนูได้ โดยแสดงสถานะและปุ่มหยุดแยกตามเครื่องมือ ภายในเมนูจะแสดงโปรแกรมที่ต้องใช้และปุ่มดาวน์โหลด/ติดตั้งจากแหล่งทางการ ต้องมี Windows Package Manager (App Installer) สำหรับโปรแกรมส่วนใหญ่ Windows อาจขอสิทธิ์หรือการยืนยันเพิ่มเติม ส่วนไดรเวอร์ NVIDIA ต้องเลือกและติดตั้งผ่าน NVIDIA App ตามรุ่นอุปกรณ์ ดู [รายการเครื่องมือทั้งหมด](docs/tools.md)

เมื่อย่อหน้าต่าง โปรแกรมจะอยู่ใน system tray คลิกไอคอนเพื่อเปิดกลับ หรือคลิกขวาเพื่อเปิดและออกจากโปรแกรม

- **OCR & Translate:** วางภาพ เลือกไฟล์หรือจับภาพหน้าจอเพื่ออ่านด้วย PaddleOCR ในเครื่อง หรือเลือกพื้นที่บนจอเพื่อแปลทับเป็น overlay ที่ปิดและเลือกใหม่ได้ เลือก Google Translate, Ollama, OpenAI, Gemini, Groq, OpenRouter หรือ API ที่เข้ากันได้เพื่อแปล ข้อความจะถูกส่งไปยังบริการที่เลือกและอาจมีค่าใช้จ่าย ส่วน API key เก็บใน Windows Credential Manager; custom API ใช้ HTTPS หรือ HTTP เฉพาะ loopback บางเกมโหมดเต็มจอหรือเนื้อหาที่ป้องกันอาจจับภาพไม่ได้
- **SDXL Inpainting:** ติดตั้ง Python และ runtime แล้วดาวน์โหลดโมเดลจากหน้า OCR ก่อนกดลบข้อความ ใช้ NVIDIA CUDA และพื้นที่หลาย GB ภาพใหญ่จะถูกย่อระหว่างประมวลผล ตำแหน่ง สี ขอบ และพื้นหลังเป็นค่าประมาณ ผลการเติมภาพอาจไม่ตรงต้นฉบับ
- **Disk Management & File Tools:** รวม Disk Analyzer, Disk Cleanup และ File Recovery ไว้ในเมนูเดียว การกู้ไฟล์ที่ลบถาวรใช้ Windows File Recovery พร้อมสิทธิ์ผู้ดูแลและไดรฟ์ปลายทางคนละไดรฟ์ โดยไม่รับประกันผล
- **Network Tools:** ตรวจ MAC address, DNS, ping หลายปลายทาง, traceroute, TCP และใบรับรอง TLS พร้อมดูสถานะ Firewall จัดการแต่ละโปรไฟล์และกฎโปรแกรมที่สร้างโดย KUtilities การเปลี่ยน Firewall ต้องได้รับสิทธิ์ผู้ดูแล
- **Universal File Converter:** ใช้ FFmpeg สำหรับภาพ/เสียง/วิดีโอ และ LibreOffice สำหรับเอกสาร
- **AI Assistant:** เปิดเมนู AI Assistant เลือก Ollama ในเครื่อง หรือ OpenAI, Gemini และ OpenRouter แล้วใส่ API key เพื่อโหลดรายชื่อโมเดลอัตโนมัติ หรือระบุ model ID เอง ข้อความที่พิมพ์และชื่อเมนูจะถูกส่งเมื่อกดส่ง บริการออนไลน์อาจมีค่าใช้จ่าย API key บันทึกใน Windows Credential Manager ของผู้ใช้ ส่วนบทสนทนาเก็บในหน่วยความจำจนปิดโปรแกรม
- **Clipboard:** ประวัติคลิปบอร์ดเก็บในเครื่องโดยไม่ได้เข้ารหัส

บริการและโมเดลที่เลือกใช้มีเงื่อนไขของผู้ให้บริการเอง โดย [Gemini API](https://ai.google.dev/gemini-api/terms) มีข้อกำหนดด้านอายุ วัตถุประสงค์ และภูมิภาค โปรดตรวจเงื่อนไขปัจจุบันก่อนใช้งานหรือเผยแพร่

### พัฒนาและทดสอบ

ต้องมี Rust stable (MSVC; โปรเจกต์ใช้ Rust edition 2024), Microsoft C++ Build Tools / Windows SDK, Node.js และ npm

หากต้องการเปลี่ยนไอคอน ให้วางภาพ PNG สี่เหลี่ยมจัตุรัสขนาด 512 × 512 พิกเซลขึ้นไป (แนะนำ 1024 × 1024) ที่ `apps/desktop/assets/app-icon.png` การ build จะสร้างไฟล์ไอคอน Windows และไอคอน tray จากภาพนี้โดยอัตโนมัติ หรือสั่ง `npm run icons` ใน `apps/desktop` เพื่อสร้างไอคอนอย่างเดียว ไอคอนที่มีอยู่เป็นภาพเริ่มต้นของโปรเจกต์

```powershell
cd apps/desktop
npm ci
npm run tauri dev
# ปิด dev server ด้วย Ctrl+C ก่อนรันคำสั่งถัดไป
npm test
npm run tauri build -- --no-bundle -- --locked
cd ../..
./scripts/package-release.ps1
```

แพ็กเกจที่ตรวจสอบแล้วอยู่ใน `target/release` ของรากโปรเจกต์ สคริปต์ใช้ Visual C++ Build Tools พร้อม x64 redistributable และรวมรายการ checksum ภายใน ZIP โดยไม่รวมโมเดล AI หรือข้อมูลส่วนตัว ดู [สถาปัตยกรรม](docs/architecture.md) และ [แนวทางพัฒนาและทดสอบ](CONTRIBUTING.md)

GitHub Actions จะทดสอบและ build บน Windows เมื่อ push, เปิด pull request หรือสั่งด้วยตนเอง โดยอ่านเวอร์ชันจาก `[workspace.package]` ใน `Cargo.toml` แล้วซิงก์เวอร์ชันสำหรับ build อัตโนมัติ ดาวน์โหลด `KUtilities-v<version>-Windows-x64` จากหน้า Actions ของ workflow run แล้วแตก ZIP ครั้งเดียวเพื่อเปิดโปรแกรม Workflow ไม่เผยแพร่ GitHub Release โดยอัตโนมัติ หากต้องการซิงก์ไฟล์เวอร์ชันในเครื่องด้วย ให้รัน `node scripts/sync-version.mjs` จากรากโปรเจกต์

### เครดิตและไลเซนส์

ดู [Third-party credits and licenses](THIRD_PARTY_NOTICES.md) และ [dependency inventory](THIRD_PARTY_DEPENDENCIES.md) เครดิตและไลเซนส์หลักสามารถเปิดดูได้จากหน้าหลักของโปรแกรม โมเดลและโปรแกรมที่ดาวน์โหลดมีเงื่อนไขของผู้พัฒนาแต่ละราย

---

<a id="english"></a>

## English

KUtilities is a Windows productivity toolkit built with Rust, Tauri 2, React and TypeScript.

### Getting started

Extract `KUtilities-windows-x64.zip` and run `kutilities-desktop.exe`, keeping the DLLs alongside the executable. The app requires 64-bit Windows 10 or 11 and Microsoft Edge WebView2 Runtime. PaddleOCR, SDXL models and external tools can be downloaded from their respective menus. Actions requiring administrator permissions show guidance in their menus; some request approval through Windows UAC.

Choose a tool from the dashboard or Popup Toolbar. Supported tasks can continue after their menu is closed, with a separate status and stop button for each tool. Menus list required software and offer downloads or installations from official sources. Most installations require Windows Package Manager (App Installer); Windows may ask for additional permissions or confirmation. NVIDIA drivers must be selected and installed through NVIDIA App for the relevant hardware. See the [complete tool overview](docs/tools.md).

Minimizing the window keeps the app in the system tray. Click its icon to restore the window, or right-click it to open or quit the app.

- **OCR & Translate:** Paste an image, choose a file or capture part of the screen to read text locally with PaddleOCR. You can also select a screen area and display the translation in place as an overlay, then close it or select again. Translate using Google Translate, Ollama, OpenAI, Gemini, Groq, OpenRouter or a compatible API. Text is sent to the selected service and charges may apply. API keys are stored in Windows Credential Manager; custom APIs use HTTPS or loopback-only HTTP. Some exclusive fullscreen games or protected content may not be capturable.
- **SDXL Inpainting:** Install Python and the runtime, then download the model from the OCR menu before removing text. This requires NVIDIA CUDA and several GB of storage. Large images are reduced during processing; text position, color, border and background are approximate, and the filled image may differ from the original.
- **Disk Management & File Tools:** Includes Disk Analyzer, Disk Cleanup and File Recovery. Recovering permanently deleted files uses Windows File Recovery, administrator privileges and a destination on a different drive; recovery is not guaranteed.
- **Network Tools:** Inspect MAC addresses, DNS, multiple ping targets, traceroutes, TCP and TLS certificates. View firewall status and manage profiles and program rules created by KUtilities. Firewall changes require administrator privileges.
- **Universal File Converter:** Uses FFmpeg for images, audio and video, and LibreOffice for documents.
- **AI Assistant:** Choose local Ollama or OpenAI, Gemini or OpenRouter. Enter an API key to load available models automatically, or enter a model ID manually. Messages and the current menu name are sent when you submit a request; online services may charge fees. API keys are stored in Windows Credential Manager, while conversations remain in memory until the app closes.
- **Clipboard:** Clipboard history is stored locally without encryption.

Services and models have their own terms. The [Gemini API terms](https://ai.google.dev/gemini-api/terms) include age, purpose and regional restrictions; review the current terms before use or redistribution.

### Development and testing

Install Rust stable with the MSVC toolchain (the project uses Rust edition 2024), Microsoft C++ Build Tools and Windows SDK, Node.js, and npm.

To change the app icon, replace `apps/desktop/assets/app-icon.png` with a square PNG of at least 512 × 512 pixels (1024 × 1024 recommended). The build generates Windows and tray icons automatically. To generate icons separately, run `npm run icons` in `apps/desktop`.

```powershell
cd apps/desktop
npm ci
npm run tauri dev
# Stop the dev server with Ctrl+C before running the following commands.
npm test
npm run tauri build -- --no-bundle -- --locked
cd ../..
./scripts/package-release.ps1
```

The verified package is written to the root project's `target/release` directory. Packaging uses Visual C++ Build Tools and the x64 redistributable, and includes a checksum manifest in the ZIP. AI models and personal data are excluded. See the [architecture notes](docs/architecture.md) and [development and testing guide](CONTRIBUTING.md).

GitHub Actions tests and builds on Windows for pushes, pull requests and manual runs. It reads the version from `[workspace.package]` in `Cargo.toml` and synchronizes build versions automatically. Download `KUtilities-v<version>-Windows-x64` from the workflow run's Actions page and extract the ZIP once. The workflow does not publish a GitHub Release automatically. To synchronize version files locally, run `node scripts/sync-version.mjs` from the project root.

### Credits and licenses

See [third-party credits and licenses](THIRD_PARTY_NOTICES.md) and the [dependency inventory](THIRD_PARTY_DEPENDENCIES.md). Main credits and licenses are also available from the app's dashboard. Downloaded models and programs are subject to their respective developers' terms.
