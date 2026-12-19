export type MousePathPoint={x:number;y:number;ms:number;dragging:boolean};
export function projectMousePath(points:MousePathPoint[]) {
 if(!points.length)return null;
 let minX=points[0].x,maxX=minX,minY=points[0].y,maxY=minY;
 for(const point of points){minX=Math.min(minX,point.x);maxX=Math.max(maxX,point.x);minY=Math.min(minY,point.y);maxY=Math.max(maxY,point.y)}
 const width=maxX-minX,height=maxY-minY,scale=Math.min(560/Math.max(width,1),170/Math.max(height,1));
 const offsetX=(600-width*scale)/2,offsetY=(210-height*scale)/2;
 const coords=points.map(p=>({x:offsetX+(p.x-minX)*scale,y:offsetY+(p.y-minY)*scale}));
 let moving="",dragging="";
 for(let i=1;i<points.length;i++){const a=coords[i-1],b=coords[i],line=`M${a.x.toFixed(2)} ${a.y.toFixed(2)}L${b.x.toFixed(2)} ${b.y.toFixed(2)}`;if(points[i].dragging)dragging+=line;else moving+=line;}
 return {moving,dragging,start:coords[0],end:coords[coords.length-1],startPoint:points[0],endPoint:points[points.length-1],count:points.length};
}
