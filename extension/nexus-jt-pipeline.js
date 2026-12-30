(() => {
  "use strict";

  function validateMesh(mesh) {
    if (!mesh || !(mesh.positions instanceof Float32Array)) {
      throw new TypeError("Decoder must return positions as Float32Array");
    }
    if (mesh.positions.length === 0 || mesh.positions.length % 3 !== 0) {
      throw new Error("Mesh positions must contain xyz triples");
    }
    if (mesh.indices != null &&
        !(mesh.indices instanceof Uint16Array) &&
        !(mesh.indices instanceof Uint32Array)) {
      throw new TypeError("Mesh indices must be Uint16Array or Uint32Array");
    }
    if (mesh.indices && mesh.indices.length === 0) {
      throw new Error("Mesh indices are empty");
    }
    return mesh;
  }

  function validateMeshes(meshes) {
    if (!Array.isArray(meshes) || meshes.length === 0) throw new Error("Decoder returned no meshes");
    return meshes.map(validateMesh);
  }

  async function decodeMultipart(arrayBuffer, contentType, decoderAdapter) {
    if (!window.NexusMultipart) throw new Error("NexusMultipart is not loaded");
    if (!decoderAdapter || typeof decoderAdapter.decode !== "function") {
      throw new Error("No JT decoder adapter is installed. Raw segments cannot be rendered as geometry.");
    }
    const multipart = window.NexusMultipart.parse(arrayBuffer, contentType);
    const meshes = await decoderAdapter.decode(multipart.parts);
    if (!Array.isArray(meshes) || meshes.length === 0) {
      throw new Error("JT decoder returned no meshes");
    }
    return validateMeshes(meshes);
  }

  window.NexusJTPipeline = Object.freeze({ decodeMultipart, validateMesh, validateMeshes });
})();
