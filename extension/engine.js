(() => {
  "use strict";
  const state={started:false,frames:0,lastFrameAt:0,host:null,renderer:null};
  function start(host,rendererFactory){
    if(state.started) throw new Error("Nexus engine is already started");
    const mounted=window.NexusViewer.mount(host,rendererFactory);
    state.host=host;state.renderer=mounted.renderer;state.started=true;
    return {surface:mounted.canvas,diagnostics};
  }
  function diagnostics(){return {started:state.started,frames:state.frames,rendererAvailable:!!state.renderer};}
  function stop(){state.renderer?.stop?.();state.host?.querySelector("#nexus-engine-surface")?.remove();state.started=false;state.host=null;state.renderer=null;}
  window.NexusEngine=Object.freeze({start,stop,diagnostics});
})();
