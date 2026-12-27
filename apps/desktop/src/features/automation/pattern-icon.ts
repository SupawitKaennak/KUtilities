import { isPatternIcon } from "./pattern-model";

/** Store a small PNG thumbnail with the pattern, not a path to the source file. */
export async function makePatternIcon(file:File):Promise<string>{
 if(!["image/png","image/jpeg","image/webp"].includes(file.type)||file.size>5*1024*1024)throw new Error("เลือกรูป PNG, JPEG หรือ WebP ขนาดไม่เกิน 5 MB");
 const url=URL.createObjectURL(file);
 try{
  const image=new Image();image.src=url;await image.decode();
  if(!image.naturalWidth||!image.naturalHeight)throw new Error("ไม่สามารถอ่านรูปภาพได้");
  const scale=Math.min(48/image.naturalWidth,48/image.naturalHeight,1);
  const canvas=document.createElement("canvas");canvas.width=Math.max(1,Math.round(image.naturalWidth*scale));canvas.height=Math.max(1,Math.round(image.naturalHeight*scale));
  const context=canvas.getContext("2d");if(!context)throw new Error("ไม่สามารถอ่านรูปภาพได้");
  context.drawImage(image,0,0,canvas.width,canvas.height);
  const result=canvas.toDataURL("image/png");if(!isPatternIcon(result))throw new Error("ไม่สามารถอ่านรูปภาพได้");return result;
 } finally {URL.revokeObjectURL(url)}
}
