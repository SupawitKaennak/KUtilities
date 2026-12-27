/** Coordinates in vmin around the wheel centre. */
export function wheelPoint(angleDegrees:number,radius:number){const angle=angleDegrees*Math.PI/180;return {x:Number((Math.cos(angle)*radius).toFixed(4)),y:Number((Math.sin(angle)*radius).toFixed(4))}}
export function childAngle(parentAngle:number,index:number,count:number){return parentAngle+(index-(count-1)/2)*18}
