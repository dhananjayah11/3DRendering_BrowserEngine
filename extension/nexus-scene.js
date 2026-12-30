(() => {
  "use strict";
  const ID_KEYS = ["occurrenceUid", "componentUid", "itemRevisionUid", "uid"];
  const finiteMatrix = m => Array.isArray(m) || m instanceof Float32Array ? m.length === 16 && Array.from(m).every(Number.isFinite) : false;
  function multiply(a,b) {
    const o=new Float32Array(16);
    for(let c=0;c<4;c++) for(let r=0;r<4;r++) o[c*4+r]=a[r]*b[c*4]+a[4+r]*b[c*4+1]+a[8+r]*b[c*4+2]+a[12+r]*b[c*4+3];
    return o;
  }
  function identity(){return new Float32Array([1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]);}
  function create() {
    const nodes=new Map(), meshes=new Map();
    function addNode(n) {
      if(!n || n.id==null) throw new Error("Scene node requires id");
      const id=String(n.id); if(nodes.has(id)) throw new Error(`Duplicate scene node ${id}`);
      const local=n.transform ? new Float32Array(n.transform) : identity();
      if(!finiteMatrix(local)) throw new Error(`Invalid transform for ${id}`);
      nodes.set(id,{id,parent:n.parent==null?null:String(n.parent),transform:local,visible:n.visible!==false,identity:n.identity||{},name:n.name||id,world:null});
    }
    function resolveWorld(id, visiting=new Set()) {
      const n=nodes.get(String(id)); if(!n) throw new Error(`Unknown scene node ${id}`);
      if(n.world) return n.world;
      if(visiting.has(n.id)) throw new Error(`Scene graph cycle at ${n.id}`);
      visiting.add(n.id);
      n.world=n.parent ? multiply(resolveWorld(n.parent,visiting),n.transform) : n.transform;
      visiting.delete(n.id); return n.world;
    }
    function load(data) {
      nodes.clear(); meshes.clear();
      for(const n of (data.nodes||[])) addNode(n);
      for(const n of nodes.values()) if(n.parent && !nodes.has(n.parent)) throw new Error(`Missing parent ${n.parent} for ${n.id}`);
      for(const n of nodes.values()) resolveWorld(n.id);
      for(const m of (data.meshes||[])) {
        const nodeId=String(m.nodeId ?? m.id); if(!nodes.has(nodeId)) throw new Error(`Mesh ${m.id} references missing node ${nodeId}`);
        meshes.set(String(m.id),{...m,nodeId,worldTransform:nodes.get(nodeId).world,identity:nodes.get(nodeId).identity});
      }
      return diagnostics();
    }
    function diagnostics(){return {nodeCount:nodes.size,meshCount:meshes.size,occurrenceCount:[...nodes.values()].filter(n=>n.identity.occurrenceUid).length};}
    function candidates(query) {
      const q=String(query||"").toLowerCase();
      return [...nodes.values()].map(n=>{
        let score=0, evidence=[];
        for(const k of ID_KEYS) if(n.identity[k] && String(n.identity[k]).toLowerCase()===q){score+=100;evidence.push(k+" exact");}
        if(n.name.toLowerCase()===q){score+=30;evidence.push("name exact");}
        else if(q && n.name.toLowerCase().includes(q)){score+=10;evidence.push("name partial");}
        return {nodeId:n.id,name:n.name,score,evidence,identity:n.identity};
      }).filter(x=>x.score>0).sort((a,b)=>b.score-a.score);
    }
    function getMesh(id){return meshes.get(String(id))||null;}
    return {load,candidates,getMesh,diagnostics,clear(){nodes.clear();meshes.clear();}};
  }
  window.NexusScene={create};
})();
