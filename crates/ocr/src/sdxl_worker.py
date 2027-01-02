"""Local SDXL inference. Image bytes remain in memory and are never sent to a service."""
import contextlib
import io
import struct
import sys
from pathlib import Path

MAX_IMAGE = 24 * 1024 * 1024

def read_exact(stream, size):
    data = bytearray()
    while len(data) < size:
        part = stream.read(min(1048576, size - len(data)))
        if not part:
            raise ValueError('Incomplete image input')
        data.extend(part)
    return bytes(data)

def run():
    import torch
    from PIL import Image
    from diffusers import AutoPipelineForInpainting
    root = Path(sys.argv[1])
    source_size, mask_size = struct.unpack('<II', read_exact(sys.stdin.buffer, 8))
    if not 0 < source_size <= MAX_IMAGE or not 0 < mask_size <= MAX_IMAGE:
        raise ValueError('Invalid image or mask size')
    image = Image.open(io.BytesIO(read_exact(sys.stdin.buffer, source_size)))
    mask = Image.open(io.BytesIO(read_exact(sys.stdin.buffer, mask_size)))
    if image.size != mask.size or image.width * image.height > 16000000:
        raise ValueError('Invalid image or mask dimensions')
    image = image.convert('RGB')
    mask = mask.convert('L')
    if not torch.cuda.is_available():
        raise RuntimeError('CUDA is unavailable. SDXL requires a compatible NVIDIA GPU and CUDA runtime.')
    w, h = image.size
    scale = min(1024 / max(w, h), 1.0)
    size = (max(64, round(w * scale / 64) * 64), max(64, round(h * scale / 64) * 64))
    pipe = AutoPipelineForInpainting.from_pretrained(str(root / 'model'), torch_dtype=torch.float16, variant='fp16', local_files_only=True, use_safetensors=True)
    pipe.enable_sequential_cpu_offload()
    pipe.enable_vae_slicing()
    pipe.enable_vae_tiling()
    result = pipe(prompt='clean background, matching surroundings, no text', negative_prompt='text, letters, watermark', image=image.resize(size, Image.Resampling.LANCZOS), mask_image=mask.resize(size, Image.Resampling.NEAREST), num_inference_steps=20, guidance_scale=5.0, strength=0.99).images[0]
    output = Image.composite(result.resize((w, h), Image.Resampling.LANCZOS), image, mask)
    buffer = io.BytesIO()
    output.save(buffer, format='PNG')
    sys.__stdout__.buffer.write(buffer.getvalue())

try:
    with contextlib.redirect_stdout(sys.stderr):
        run()
except Exception as error:
    print(str(error), file=sys.stderr, flush=True)
    sys.exit(1)
