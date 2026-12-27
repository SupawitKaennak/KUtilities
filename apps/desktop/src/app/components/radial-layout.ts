export type Direction="up"|"down"|"left"|"right";
export function isDirection(value:string):value is Direction{return ["up","down","left","right"].includes(value)}
export function radialPosition(index:number,total:number,direction:Direction):{left:string;top:string}{
  const points=total===2?[[25,42],[75,42]]:[[16,70],[50,25],[84,70]];
  const [x,y]=points[index]??[50,25];
  const [horizontal,vertical]=direction==="down"?[x,100-y]:direction==="right"?[100-y,x]:direction==="left"?[y,x]:[x,y];
  return {left:`${horizontal}%`,top:`${vertical}%`};
}
