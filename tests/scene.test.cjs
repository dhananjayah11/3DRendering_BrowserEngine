const assert = require('node:assert/strict');
global.window = {};
require('../extension/nexus-scene.js');
const scene = window.NexusScene.create();
const I = [1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1];
const T = [1,0,0,0, 0,1,0,0, 0,0,1,0, 4,5,6,1];
const result = scene.load({
  nodes: [
    {id:'root', transform:I, identity:{uid:'root'}, name:'Assembly'},
    {id:'occ-1', parent:'root', transform:T, identity:{occurrenceUid:'occ-1', itemRevisionUid:'item-A'}, name:'Bracket'},
    {id:'occ-2', parent:'root', transform:I, identity:{occurrenceUid:'occ-2', itemRevisionUid:'item-A'}, name:'Bracket'}
  ],
  meshes: [
    {id:'mesh-1', nodeId:'occ-1', positions:new Float32Array([0,0,0,1,0,0,0,1,0])},
    {id:'mesh-2', nodeId:'occ-2', positions:new Float32Array([0,0,0,1,0,0,0,1,0])}
  ]
});
assert.equal(result.nodeCount,3); assert.equal(result.meshCount,2); assert.equal(result.occurrenceCount,2);
assert.equal(scene.getMesh('mesh-1').worldTransform[12],4);
assert.equal(scene.getMesh('mesh-1').identity.occurrenceUid,'occ-1');
assert.equal(scene.candidates('occ-1')[0].nodeId,'occ-1');
assert.throws(()=>scene.load({nodes:[{id:'a',parent:'b'},{id:'b',parent:'a'}],meshes:[]}),/cycle/);
console.log('Nexus scene graph/identity fixture: PASS');
