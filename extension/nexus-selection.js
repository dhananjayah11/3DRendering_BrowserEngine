(() => {
  "use strict";
  const ID_ATTRS=["data-occurrence-uid","data-object-uid","data-uid","data-aw-uid","data-model-object-uid"];
  function identityOf(node){if(!node||!node.getAttribute)return null;for(const a of ID_ATTRS){const v=node.getAttribute(a);if(v)return v;}return null;}
  function create({canvas,renderer,viewer}) {
    const byIdentity=new Map(),byMeshId=new Map(),selected=new Set();
    let lastOrigin=null,guard=false,unresolved=0,treeMisses=0;
    const emit=(name,detail)=>canvas.dispatchEvent(new CustomEvent(name,{detail,bubbles:true}));
    function registerMeshes(meshes){byIdentity.clear();byMeshId.clear();for(const m of meshes){const id=String(m.id);byMeshId.set(id,m);const x=m.identity||{};const uid=x.occurrenceUid||x.componentUid||x.uid;if(uid){const key=String(uid);const a=byIdentity.get(key)||[];a.push(m);byIdentity.set(key,a);}}}
    function findTreeNode(uid){for(const a of ID_ATTRS){const n=viewer.querySelector(`[${a}="${CSS.escape(String(uid))}"]`);if(n)return n;}return null;}
    function updateRenderSelection(){if(renderer.selectMany)renderer.selectMany([...selected]);else renderer.select(selected.values().next().value??null);}
    function selectIdentity(uid,source,opts={}){
      if(!uid)return {selected:false,reason:"missing-identity"};
      const matches=byIdentity.get(String(uid))||[];
      if(matches.length!==1){unresolved++;return {selected:false,reason:matches.length?"ambiguous-identity":"identity-not-mapped",uid:String(uid),matches:matches.length};}
      const mesh=matches[0];
      if(opts.additive)selected.add(String(mesh.id));else {selected.clear();selected.add(String(mesh.id));}
      lastOrigin=source;updateRenderSelection();
      emit("nexus:selection-changed",{uid:String(uid),meshId:String(mesh.id),source,selectedMeshIds:[...selected]});
      return {selected:true,uid:String(uid),meshId:String(mesh.id)};
    }
    function onCanvasClick(e){const hit=renderer.pick(e.clientX,e.clientY);if(!hit){if(!e.ctrlKey&&!e.metaKey){selected.clear();updateRenderSelection();emit("nexus:selection-cleared",{source:"3d-viewer"});}return;}
      const x=hit.identity||{},uid=x.occurrenceUid||x.componentUid||x.uid;
      if(!uid){unresolved++;emit("nexus:selection-unresolved",{meshId:hit.id,reason:"missing-occurrence-identity"});return;}
      const r=selectIdentity(uid,"3d-viewer",{additive:e.ctrlKey||e.metaKey});if(!r.selected)return;
      guard=true;const node=findTreeNode(uid);if(node){node.dispatchEvent(new MouseEvent("click",{bubbles:true,cancelable:true,view:window}));}else{treeMisses++;emit("nexus:tree-node-not-found",{uid:String(uid)});}queueMicrotask(()=>{guard=false;});
    }
    function onTreeClick(e){if(guard||lastOrigin==="3d-viewer"){lastOrigin=null;return;}const node=e.target.closest(ID_ATTRS.map(a=>`[${a}]`).join(","));const uid=identityOf(node);if(uid)selectIdentity(uid,"assembly-tree",{additive:e.ctrlKey||e.metaKey});}
    canvas.addEventListener("click",onCanvasClick);viewer.addEventListener("click",onTreeClick,true);
    return {registerMeshes,selectIdentity,clear(){selected.clear();updateRenderSelection();emit("nexus:selection-cleared",{source:"api"});},diagnostics(){return {mappedIdentityKeys:byIdentity.size,loadedMeshes:byMeshId.size,selectedMeshIds:[...selected],unresolved,treeNodeMisses:treeMisses,identityAttributes:ID_ATTRS};},destroy(){canvas.removeEventListener("click",onCanvasClick);viewer.removeEventListener("click",onTreeClick,true);}};
  }
  window.NexusSelection={create};
})();
