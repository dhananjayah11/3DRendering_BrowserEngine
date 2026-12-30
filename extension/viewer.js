(() => {
  "use strict";
  const ID = "nexus-engine-surface";
  function mount(host, rendererFactory) {
    if (!(host instanceof Element)) throw new TypeError("Nexus viewer host must be an Element");
    if (host.querySelector(`#${ID}`)) return host.querySelector(`#${ID}`);
    const canvas=document.createElement("canvas"); canvas.id=ID; canvas.dataset.nexusOwned="true";
    canvas.setAttribute("aria-label","Nexus engine rendering surface");
    Object.assign(canvas.style,{display:"block",width:"100%",height:"100%",minHeight:"240px"});
    host.appendChild(canvas);
    try { const renderer=rendererFactory(canvas); return {canvas,renderer,destroy(){renderer.stop?.();canvas.remove();}}; }
    catch(error){canvas.remove();throw error;}
  }
  window.NexusViewer=Object.freeze({mount});
})();
