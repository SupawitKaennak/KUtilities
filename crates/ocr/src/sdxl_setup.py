import os, sys, json, subprocess, hashlib
from pathlib import Path
ROOT=Path(sys.argv[2]); ROOT.mkdir(parents=True,exist_ok=True)
VENV=ROOT/'runtime'; PY=VENV/'Scripts'/'python.exe'; MODEL=ROOT/'model'
REV='115134f363124c53c7d878647567d04daf26e41e'
REPO='diffusers/stable-diffusion-xl-1.0-inpainting-0.1'
WEIGHTS={
 'text_encoder/model.fp16.safetensors':(246144867,'fc83cf401d930147807e7c44021c164bcc5508c9d4cc0ff35f4e354685ca9cd0'),
 'text_encoder_2/model.fp16.safetensors':(1389382884,'a8622bd41f8d359df484fdf9de091edb9337a2fd747f0a5c9c320a62e24d1fd3'),
 'unet/diffusion_pytorch_model.fp16.safetensors':(5135178560,'6470840731e98cc16713ddf3ac7ee458c9fdbcb881a98c6727cd4a938f227d3f'),
 'vae/diffusion_pytorch_model.fp16.safetensors':(167335338,'4ad62825e5c8b31eefb77355ba6693785619bf7d669d9b1a6fd9f19dec6d65b3')}

def setup():
 if not ((3,10) <= sys.version_info[:2] <= (3,14)): raise RuntimeError('Python 3.10–3.14 is required for the SDXL runtime')
 mode=sys.argv[3]
 (ROOT/'runtime.ready').unlink(missing_ok=True)
 print('KUTILITIES_STAGE:runtime',flush=True)
 subprocess.run([sys.executable,'-m','venv',str(VENV)],check=True)
 # Older Python versions bundle pip without machine-readable download progress.
 print('KUTILITIES_STAGE:bootstrap',flush=True)
 subprocess.run([str(PY),'-m','pip','install','--disable-pip-version-check','--upgrade','pip>=25,<27'],check=True)
 print('KUTILITIES_STAGE:torch',flush=True)
 cmd=[str(PY),'-m','pip','install','--disable-pip-version-check','--progress-bar','raw','torch==2.11.0']
 if mode=='cuda': cmd+=['--index-url','https://download.pytorch.org/whl/cu128']
 subprocess.run(cmd,check=True)
 print('KUTILITIES_STAGE:dependencies',flush=True)
 subprocess.run([str(PY),'-m','pip','install','--disable-pip-version-check','--progress-bar','raw','diffusers==0.36.0','transformers==4.57.6','accelerate==1.12.0','huggingface_hub>=0.34,<1.0','safetensors','Pillow'],check=True)
 print('KUTILITIES_STAGE:checking',flush=True)
 subprocess.run([str(PY),'-c','import torch,diffusers,transformers,accelerate,huggingface_hub,PIL; print("Runtime ready; CUDA:",torch.cuda.is_available())'],check=True)
 (ROOT/'runtime.ready').write_text('1',encoding='utf-8')

def download():
 from huggingface_hub import snapshot_download
 (ROOT/'model.ready').unlink(missing_ok=True)
 print('KUTILITIES_STAGE:model_download',flush=True)
 print('Downloading SDXL FP16 model (about 7 GB)...',flush=True)
 snapshot_download(repo_id=REPO, revision=REV, local_dir=str(MODEL), allow_patterns=['*.json','*.txt','*.model','*.fp16.safetensors'],max_workers=3)
 print('KUTILITIES_STAGE:model_verify',flush=True)
 for name,(size,digest) in WEIGHTS.items():
  path=MODEL/name
  if path.stat().st_size!=size: raise RuntimeError('Wrong model size: '+name)
  print('Verifying '+name,flush=True); h=hashlib.sha256()
  with path.open('rb') as f:
   for chunk in iter(lambda:f.read(4*1024*1024),b''): h.update(chunk)
  if h.hexdigest()!=digest: raise RuntimeError('Model checksum failed: '+name)
 (ROOT/'model.ready').write_text(REV,encoding='utf-8')
 print('Model ready',flush=True)

def inpaint():
 import base64,io
 import torch
 from PIL import Image
 from diffusers import AutoPipelineForInpainting
 data=json.load(sys.stdin)
 img=Image.open(io.BytesIO(base64.b64decode(data['image'],validate=True))).convert('RGB')
 mask=Image.open(io.BytesIO(base64.b64decode(data['mask'],validate=True))).convert('L')
 if img.size!=mask.size or img.width*img.height>16000000: raise ValueError('Invalid image or mask')
 if not torch.cuda.is_available(): raise RuntimeError('CUDA is unavailable. Install the NVIDIA CUDA runtime from the OCR menu; CPU inference is disabled because SDXL is very slow.')
 # SDXL operates on 1024px tiles; resize the whole image for inference and composite only the masked area.
 # This retains the original unmasked pixels and resolution.
 w,h=img.size; scale=min(1024/max(w,h),1.0); sw=max(64,round(w*scale/64)*64); sh=max(64,round(h*scale/64)*64)
 model_img=img.resize((sw,sh),Image.Resampling.LANCZOS); model_mask=mask.resize((sw,sh),Image.Resampling.NEAREST)
 pipe=AutoPipelineForInpainting.from_pretrained(str(MODEL),torch_dtype=torch.float16,variant='fp16',local_files_only=True,use_safetensors=True)
 pipe.enable_sequential_cpu_offload(); pipe.enable_vae_slicing(); pipe.enable_vae_tiling()
 result=pipe(prompt='clean background, matching surroundings, no text',negative_prompt='text, letters, watermark',image=model_img,mask_image=model_mask,num_inference_steps=20,guidance_scale=5.0,strength=0.99).images[0]
 result=result.resize((w,h),Image.Resampling.LANCZOS)
 output=Image.composite(result,img,mask); buf=io.BytesIO(); output.save(buf,format='PNG')
 sys.__stdout__.write(base64.b64encode(buf.getvalue()).decode('ascii'))

if __name__=='__main__':
 try:
  if sys.argv[1]=='inpaint':
   import contextlib
   with contextlib.redirect_stdout(sys.stderr): inpaint()
  else: {'setup':setup,'download':download}[sys.argv[1]]()
 except Exception as e:
  print(str(e),file=sys.stderr,flush=True); sys.exit(1)
