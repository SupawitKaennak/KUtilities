import test from "node:test";
import assert from "node:assert/strict";
import { mergeDiskPage } from "../src/features/storage/disk-pages.ts";

const entry=(id)=>({id,name:`file-${id}`,directory:false,size:1,files:1,directories:0});
const page=(id,children,tiles=[])=>({current:{...entry(id),directory:true},path:`/${id}`,ancestors:[],children,total:2,offset:0,tiles});
test("adding a table page keeps the existing treemap and earlier rows",()=>{
 const tile={...entry(3),children:[]},first=page(1,[entry(4)],[tile]),next=page(1,[entry(5)]);
 const result=mergeDiskPage(first,next,true);
 assert.deepEqual(result.children.map(item=>item.id),[4,5]);assert.deepEqual(result.tiles,[tile]);
 assert.deepEqual(first.children.map(item=>item.id),[4]);assert.deepEqual(next.tiles,[]);
});
test("a different folder or new scan replaces rather than appends",()=>{
 const first=page(1,[entry(4)]),other=page(2,[entry(5)]);
 assert.equal(mergeDiskPage(first,other,true),other);
 assert.equal(mergeDiskPage(first,other,false),other);
});
