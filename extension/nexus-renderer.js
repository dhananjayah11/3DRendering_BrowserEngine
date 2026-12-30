(() => {
  "use strict";
  const VS = `#version 300 es
  in vec3 aPosition;
  uniform mat4 uMvp;
  uniform mat4 uModel;
  void main(){ gl_Position = uMvp * uModel * vec4(aPosition, 1.0); }`;
  const FS = `#version 300 es
  precision highp float;
  uniform vec4 uColor;
  out vec4 outColor;
  void main(){ outColor = uColor; }`;
  const PICK_FS = `#version 300 es
  precision highp float;
  uniform vec4 uPickColor;
  out vec4 outColor;
  void main(){ outColor = uPickColor; }`;

  function compile(gl, type, source) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, source);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      const msg = gl.getShaderInfoLog(sh);
      gl.deleteShader(sh);
      throw new Error(msg || "Shader compilation failed");
    }
    return sh;
  }
  function makeProgram(gl) {
    const p = gl.createProgram();
    gl.attachShader(p, compile(gl, gl.VERTEX_SHADER, VS));
    gl.attachShader(p, compile(gl, gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(p) || "Program link failed");
    }
    return p;
  }
  function mul(a,b) {
    const o = new Float32Array(16);
    for (let c=0;c<4;c++) for(let r=0;r<4;r++)
      o[c*4+r]=a[r]*b[c*4]+a[4+r]*b[c*4+1]+a[8+r]*b[c*4+2]+a[12+r]*b[c*4+3];
    return o;
  }
  function perspective(fov, aspect, near, far) {
    const f=1/Math.tan(fov/2), nf=1/(near-far);
    return new Float32Array([f/aspect,0,0,0,0,f,0,0,0,0,(far+near)*nf,-1,0,0,2*far*near*nf,0]);
  }
  function lookAt(eye, center, up) {
    const norm=v=>{const n=Math.hypot(...v);return v.map(x=>x/n);};
    const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
    const sub=(a,b)=>a.map((x,i)=>x-b[i]);
    const z=norm(sub(eye,center)), x=norm(cross(up,z)), y=cross(z,x);
    return new Float32Array([
      x[0],y[0],z[0],0, x[1],y[1],z[1],0, x[2],y[2],z[2],0,
      -x[0]*eye[0]-x[1]*eye[1]-x[2]*eye[2],
      -y[0]*eye[0]-y[1]*eye[1]-y[2]*eye[2],
      -z[0]*eye[0]-z[1]*eye[1]-z[2]*eye[2],1
    ]);
  }
  function create(canvas) {
    const gl=canvas.getContext("webgl2",{alpha:true,antialias:true});
    if(!gl) throw new Error("WebGL2 is unavailable");
    const p=makeProgram(gl), loc=gl.getAttribLocation(p,"aPosition"), mvpLoc=gl.getUniformLocation(p,"uMvp");
    const colorLoc=gl.getUniformLocation(p,"uColor"), modelLoc=gl.getUniformLocation(p,"uModel");
    const pickProgram=gl.createProgram(); gl.attachShader(pickProgram,compile(gl,gl.VERTEX_SHADER,VS)); gl.attachShader(pickProgram,compile(gl,gl.FRAGMENT_SHADER,PICK_FS)); gl.linkProgram(pickProgram);
    if(!gl.getProgramParameter(pickProgram,gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(pickProgram)||"Pick shader link failed");
    const pickMvpLoc=gl.getUniformLocation(pickProgram,"uMvp"), pickColorLoc=gl.getUniformLocation(pickProgram,"uPickColor"), pickModelLoc=gl.getUniformLocation(pickProgram,"uModel");
    const v=new Float32Array([
      -1,-1,-1, 1,-1,-1, 1,1,-1, -1,-1,-1, 1,1,-1, -1,1,-1,
      -1,-1,1, 1,1,1, 1,-1,1, -1,-1,1, -1,1,1, 1,1,1,
      -1,-1,-1, -1,1,-1, -1,1,1, -1,-1,-1, -1,1,1, -1,-1,1,
      1,-1,-1, 1,-1,1, 1,1,1, 1,-1,-1, 1,1,1, 1,1,-1,
      -1,-1,-1, -1,-1,1, 1,-1,1, -1,-1,-1, 1,-1,1, 1,-1,-1,
      -1,1,-1, 1,1,1, -1,1,1, -1,1,-1, 1,1,-1, 1,1,1
    ]);
    const vao=gl.createVertexArray(), buffer=gl.createBuffer();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
    gl.bufferData(gl.ARRAY_BUFFER,v,gl.STATIC_DRAW);
    gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc,3,gl.FLOAT,false,0,0);
    gl.enable(gl.DEPTH_TEST);
    let running=false, raf=0, angle=0;
    let uploadedMeshes = [];
    let selectedMeshId = null;
    const selectedMeshIds = new Set();
    function clearMeshes() {
      for (const item of uploadedMeshes) {
        gl.deleteBuffer(item.buffer);
        if (item.indexBuffer) gl.deleteBuffer(item.indexBuffer);
        gl.deleteVertexArray(item.vao);
      }
      uploadedMeshes = [];
    }
    function setMeshes(meshes) {
      if (!Array.isArray(meshes) || meshes.length === 0) throw new Error("No geometry meshes supplied");
      clearMeshes();
      for (const mesh of meshes) {
        if (!(mesh.positions instanceof Float32Array) || mesh.positions.length < 9 || mesh.positions.length % 3 !== 0)
          throw new Error("Invalid mesh positions");
        const vaoMesh = gl.createVertexArray();
        const vertexBuffer = gl.createBuffer();
        gl.bindVertexArray(vaoMesh);
        gl.bindBuffer(gl.ARRAY_BUFFER, vertexBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, mesh.positions, gl.STATIC_DRAW);
        gl.enableVertexAttribArray(loc);
        gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
        let indexBuffer = null;
        if (mesh.indices) {
          indexBuffer = gl.createBuffer();
          gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
          gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
        }
        uploadedMeshes.push({ id: String(mesh.id ?? uploadedMeshes.length), identity: mesh.identity ?? null, vao: vaoMesh, buffer: vertexBuffer, indexBuffer, count: mesh.indices ? mesh.indices.length : mesh.positions.length / 3, indexed: !!mesh.indices, indexType: mesh.indices instanceof Uint32Array ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT, transform: mesh.worldTransform || mesh.transform || new Float32Array([1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]) });
      }
      if (running) { cancelAnimationFrame(raf); raf = requestAnimationFrame(frame); }
    }
    function frame() {
      if(!running) return;
      angle+=0.01;
      gl.viewport(0,0,canvas.width,canvas.height);
      gl.clearColor(0,0,0,0); gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
      const c=Math.cos(angle),s=Math.sin(angle);
      const model=new Float32Array([c,0,-s,0, 0,1,0,0, s,0,c,0, 0,0,0,1]);
      const view=lookAt([3,2.2,4],[0,0,0],[0,1,0]);
      const proj=perspective(Math.PI/4,canvas.width/Math.max(canvas.height,1),0.1,100);
      gl.useProgram(p); gl.bindVertexArray(vao);
      gl.uniformMatrix4fv(mvpLoc,false,mul(proj,mul(view,model)));
      gl.uniformMatrix4fv(modelLoc,false,new Float32Array([1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]));
      if (uploadedMeshes.length) {
        for (const item of uploadedMeshes) {
          gl.bindVertexArray(item.vao);
          gl.uniformMatrix4fv(modelLoc,false,item.transform);
          const isSelected=selectedMeshIds.has(item.id)||item.id===selectedMeshId;
          gl.uniform4f(colorLoc, isSelected ? 1.0 : 0.08, isSelected ? 0.55 : 0.82, isSelected ? 0.0 : 0.18, 1.0);
          if (item.indexed) gl.drawElements(gl.TRIANGLES, item.count, item.indexType, 0);
          else gl.drawArrays(gl.TRIANGLES, 0, item.count);
        }
      } else {
        gl.bindVertexArray(vao);
        gl.uniform4f(colorLoc,0.08,0.82,0.18,1.0);
        gl.drawArrays(gl.TRIANGLES,0,v.length/3);
      }
      raf=requestAnimationFrame(frame);
    }
    function pick(clientX, clientY) {
      if (!uploadedMeshes.length) return null;
      const rect=canvas.getBoundingClientRect(), px=Math.floor((clientX-rect.left)*canvas.width/Math.max(rect.width,1)), py=canvas.height-1-Math.floor((clientY-rect.top)*canvas.height/Math.max(rect.height,1));
      if(px<0||py<0||px>=canvas.width||py>=canvas.height) return null;
      const fb=gl.createFramebuffer(), tex=gl.createTexture(), depth=gl.createRenderbuffer();
      gl.bindTexture(gl.TEXTURE_2D,tex); gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA8,canvas.width,canvas.height,0,gl.RGBA,gl.UNSIGNED_BYTE,null); gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
      gl.bindRenderbuffer(gl.RENDERBUFFER,depth); gl.renderbufferStorage(gl.RENDERBUFFER,gl.DEPTH_COMPONENT16,canvas.width,canvas.height); gl.bindFramebuffer(gl.FRAMEBUFFER,fb); gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,tex,0); gl.framebufferRenderbuffer(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.RENDERBUFFER,depth);
      gl.viewport(0,0,canvas.width,canvas.height); gl.enable(gl.DEPTH_TEST); gl.clearColor(0,0,0,0); gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
      const c=Math.cos(angle),s=Math.sin(angle), model=new Float32Array([c,0,-s,0,0,1,0,0,s,0,c,0,0,0,0,1]), view=lookAt([3,2.2,4],[0,0,0],[0,1,0]), proj=perspective(Math.PI/4,canvas.width/Math.max(canvas.height,1),0.1,100);
      gl.useProgram(pickProgram); gl.uniformMatrix4fv(pickMvpLoc,false,mul(proj,mul(view,model)));
      uploadedMeshes.forEach((item,i)=>{const id=i+1;gl.uniform4f(pickColorLoc,(id&255)/255,((id>>8)&255)/255,((id>>16)&255)/255,1);gl.uniformMatrix4fv(pickModelLoc,false,item.transform);gl.bindVertexArray(item.vao);if(item.indexed)gl.drawElements(gl.TRIANGLES,item.count,item.indexType,0);else gl.drawArrays(gl.TRIANGLES,0,item.count);});
      const pixel=new Uint8Array(4); gl.readPixels(px,py,1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel); gl.bindFramebuffer(gl.FRAMEBUFFER,null); gl.deleteFramebuffer(fb);gl.deleteTexture(tex);gl.deleteRenderbuffer(depth);
      const index=pixel[0]+(pixel[1]<<8)+(pixel[2]<<16)-1; return index>=0&&index<uploadedMeshes.length?uploadedMeshes[index]:null;
    }
    function select(meshId){selectedMeshId=meshId==null?null:String(meshId);selectedMeshIds.clear();if(selectedMeshId!==null)selectedMeshIds.add(selectedMeshId);}
    function selectMany(ids){selectedMeshId=null;selectedMeshIds.clear();for(const id of ids||[])selectedMeshIds.add(String(id));}
    return {
      gl,
      setMeshes,
      pick,
      select,
      selectMany,
      get geometryCount(){ return uploadedMeshes.length; },
      resize(w,h){canvas.width=w;canvas.height=h;if(running){cancelAnimationFrame(raf);raf=requestAnimationFrame(frame);}},
      start(){if(!running){running=true;frame();}},
      stop(){running=false;cancelAnimationFrame(raf);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);}
    };
  }
  window.NexusRenderer={create};
})();
