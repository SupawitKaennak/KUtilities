type OcrLanguages = { language:string; target:string };
const key="kutilities-ocr-languages";
const sources=new Set(["multi","thai"]),targets=new Set(["th","en","ja","zh-CN","ko","fr","de","es"]);
let current:OcrLanguages={language:"multi",target:"th"},loaded=false;

export function readOcrLanguages():OcrLanguages {
 if(!loaded){
  loaded=true;
  try{const value=JSON.parse(localStorage.getItem(key)??"null");if(sources.has(value?.language))current.language=value.language;if(targets.has(value?.target))current.target=value.target}catch{}
 }
 return {...current};
}

export function updateOcrLanguages(patch:Partial<OcrLanguages>):void {
 readOcrLanguages();
 if(patch.language!==undefined&&sources.has(patch.language))current.language=patch.language;
 if(patch.target!==undefined&&targets.has(patch.target))current.target=patch.target;
 try{localStorage.setItem(key,JSON.stringify(current))}catch{}
}
