# Third-party credits and licenses

KUtilities includes or can download the components below. Their authors retain their respective copyrights. License terms and model usage restrictions are set by the original publishers; see the upstream license and notices before redistribution. Separately installed software and models may include additional dependencies.

| Component | Author / source | License or terms |
| --- | --- | --- |
| Tauri, Rust `windows` / `windows-sys`, Serde, image, Rayon, arboard | [Tauri](https://github.com/tauri-apps/tauri), [Rust project and respective contributors](https://crates.io/) | MIT OR Apache-2.0, subject to each package's published terms |
| Iced (native desktop preview), tiny-skia, winit | [Iced contributors](https://github.com/iced-rs/iced), [tiny-skia contributors](https://github.com/linebender/tiny-skia), [winit contributors](https://github.com/rust-windowing/winit) | MIT; winit: Apache-2.0 OR MIT |
| rfd native file dialogs | [rfd contributors](https://github.com/PolyMeilex/rfd) | MIT |
| Tokio | [Tokio contributors](https://github.com/tokio-rs/tokio) | MIT |
| React, Vite, Tailwind CSS | [React](https://github.com/facebook/react), [Vite](https://github.com/vitejs/vite), [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss) | MIT |
| lucide-react and native SVG icons derived from Lucide | [Lucide contributors](https://github.com/lucide-icons/lucide) | ISC |
| TypeScript | [Microsoft](https://github.com/microsoft/TypeScript) | Apache-2.0 |
| SQLite | [SQLite authors](https://sqlite.org/copyright.html) | Public domain; see the source for details |
| PaddleOCR PP-OCRv5 detection, multilingual and Thai ONNX models and dictionaries | [PaddlePaddle / PaddleOCR authors](https://github.com/PaddlePaddle/PaddleOCR), [detector](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx), [recognizer](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx), [Thai recognizer](https://huggingface.co/PaddlePaddle/th_PP-OCRv5_mobile_rec_onnx) | Apache-2.0 |
| paddleocr_rs_onnx | [Craun718 / PaddleOCR-rs](https://github.com/Craun718/PaddleOCR-rs) | MIT |
| Microsoft DirectML 1.15.4 redistributable | [Microsoft](https://www.nuget.org/packages/Microsoft.AI.DirectML/1.15.4) | [Microsoft DirectML software license terms](https://www.nuget.org/packages/Microsoft.AI.DirectML/1.15.4/License); the runtime binary uses different terms from the DirectML sample source repository |
| Microsoft Visual C++ Runtime redistributables | [Microsoft](https://learn.microsoft.com/en-us/cpp/windows/redistributing-visual-cpp-files) | Microsoft Visual Studio redistribution terms; runtime DLLs are included for local deployment |
| ONNX Runtime, ort | [Microsoft / ONNX Runtime](https://github.com/microsoft/onnxruntime), [ort](https://github.com/pykeio/ort) | ONNX Runtime: MIT; ort: MIT OR Apache-2.0 |
| SDXL Inpainting 0.1 | [Diffusers / Stability AI](https://huggingface.co/diffusers/stable-diffusion-xl-1.0-inpainting-0.1) | CreativeML Open RAIL++-M; model card includes additional usage restrictions |
| PyTorch, Diffusers, Transformers, Accelerate, Hugging Face Hub, Pillow | [PyTorch](https://github.com/pytorch/pytorch), [Hugging Face](https://github.com/huggingface), [Pillow](https://github.com/python-pillow/Pillow) | PyTorch BSD-3-Clause; Diffusers, Transformers, Accelerate, Hub Apache-2.0; Pillow 13.0.0 MIT-CMU (check the installed version) |
| Python | [Python Software Foundation](https://www.python.org/psf/license/) | PSF-2.0 |
| FFmpeg Essentials build, downloaded on request | [FFmpeg](https://ffmpeg.org/), [Gyan Doshi builds](https://www.gyan.dev/ffmpeg/builds/) | Gyan Essentials build: GPL-3.0; see its bundled license and source |
| LibreOffice, downloaded on request | [The Document Foundation](https://www.libreoffice.org/about-us/licenses/) | MPL-2.0 and other applicable licenses |
| Ollama, downloaded on request | [Ollama](https://github.com/ollama/ollama) | MIT; downloaded AI models have their own separate terms |
| Windows Package Manager / App Installer, Windows File Recovery | [Microsoft](https://github.com/microsoft/winget-cli) | WinGet CLI MIT; App Installer and Windows File Recovery subject to Microsoft / Store terms |
| NVIDIA display drivers and CUDA components | [NVIDIA](https://www.nvidia.com/en-us/agreements/) | NVIDIA proprietary licenses; installed separately |
| Google Translate | [Google](https://translate.google.com/) | External service and applicable Google terms; not bundled software. OCR text is transmitted for translation. |
| OpenAI API | [OpenAI](https://openai.com/policies/services-agreement/) | External API, subject to the applicable OpenAI agreement; not bundled software. |
| Gemini API | [Google AI](https://ai.google.dev/gemini-api/terms) | External API, subject to Google's API and Gemini terms. Google specifies age, purpose and regional restrictions; review the current terms before use or redistribution. |
| GroqCloud API | [Groq](https://console.groq.com/docs/legal/services-agreement) | External API, subject to the applicable Groq services agreement and model terms. |
| OpenRouter API | [OpenRouter](https://openrouter.ai/terms) | External service; OpenRouter and the selected model provider may apply separate terms. |
| Hugging Face Hub | [Hugging Face](https://huggingface.co/terms-of-service) | Model hosting service used for optional downloads; model licenses and restrictions are separate. |
| Custom compatible API | The endpoint chosen by the user | External service; its provider, model, privacy and usage terms depend on the chosen endpoint. |

The dependency inventory in [THIRD_PARTY_DEPENDENCIES.md](THIRD_PARTY_DEPENDENCIES.md) is generated from the Rust and npm lockfiles and includes build-time and platform-specific packages, some of which may not ship in a given build. Entries marked “see upstream” still require license review; inventory coverage alone does not establish redistribution compliance. Installed Python/runtime packages can vary; review the packages' own `LICENSE`/`NOTICE` files. License expressions are upstream metadata, not a legal determination. Standard texts: [MIT](https://spdx.org/licenses/MIT.html), [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0), [BSD-3-Clause](https://spdx.org/licenses/BSD-3-Clause.html), [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html), [MPL-2.0](https://www.mozilla.org/en-US/MPL/2.0/).
