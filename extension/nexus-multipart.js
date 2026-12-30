(() => {
  "use strict";

  const encoder = new TextEncoder();
  const decoder = new TextDecoder("latin1");

  function findBytes(haystack, needle, start = 0) {
    outer: for (let i = start; i <= haystack.length - needle.length; i++) {
      for (let j = 0; j < needle.length; j++) {
        if (haystack[i + j] !== needle[j]) continue outer;
      }
      return i;
    }
    return -1;
  }

  function boundaryFromContentType(contentType) {
    if (typeof contentType !== "string") throw new Error("Missing Content-Type");
    const match = contentType.match(/boundary\s*=\s*(?:"([^"]+)"|([^;]+))/i);
    if (!match) throw new Error("Multipart boundary not found in Content-Type");
    return (match[1] || match[2]).trim();
  }

  function parse(arrayBuffer, contentType) {
    if (!(arrayBuffer instanceof ArrayBuffer)) {
      throw new TypeError("Expected an ArrayBuffer response body");
    }
    const boundary = boundaryFromContentType(contentType);
    const bytes = new Uint8Array(arrayBuffer);
    const marker = encoder.encode("--" + boundary);
    const headerSeparator = encoder.encode("\r\n\r\n");
    const crlf = encoder.encode("\r\n");
    const parts = [];
    let cursor = 0;

    while (true) {
      const markerAt = findBytes(bytes, marker, cursor);
      if (markerAt < 0) break;
      let bodyStart = markerAt + marker.length;

      // Closing MIME boundary.
      if (bytes[bodyStart] === 45 && bytes[bodyStart + 1] === 45) break;
      if (bytes[bodyStart] === 13 && bytes[bodyStart + 1] === 10) bodyStart += 2;

      const headerEnd = findBytes(bytes, headerSeparator, bodyStart);
      if (headerEnd < 0) throw new Error("Malformed multipart part: header terminator missing");

      const headerText = decoder.decode(bytes.subarray(bodyStart, headerEnd));
      const headers = {};
      for (const line of headerText.split("\r\n")) {
        const colon = line.indexOf(":");
        if (colon > 0) headers[line.slice(0, colon).trim().toLowerCase()] = line.slice(colon + 1).trim();
      }

      const dataStart = headerEnd + headerSeparator.length;
      const nextMarker = findBytes(bytes, marker, dataStart);
      if (nextMarker < 0) throw new Error("Malformed multipart part: next boundary missing");
      let dataEnd = nextMarker;
      if (dataEnd >= 2 && bytes[dataEnd - 2] === 13 && bytes[dataEnd - 1] === 10) dataEnd -= 2;

      parts.push({
        headers,
        bytes: bytes.slice(dataStart, dataEnd),
        contentRange: headers["content-range"] || null,
        contentType: headers["content-type"] || null
      });
      cursor = nextMarker;
    }

    if (!parts.length) throw new Error("No multipart parts found");
    return { boundary, parts };
  }

  // Reassemble only complete, contiguous HTTP byte ranges. Never guess missing bytes.
  function assembleByteRanges(parts) {
    if (!Array.isArray(parts) || !parts.length) throw new Error("No multipart parts to assemble");
    const ranges = parts.map(part => {
      const m = String(part.contentRange || "").match(/^bytes\s+(\d+)-(\d+)\/(\d+|\*)$/i);
      if (!m) throw new Error("No usable Content-Range; response may contain JT segments, not file byte ranges.");
      const start=Number(m[1]), end=Number(m[2]), total=m[3]==="*"?null:Number(m[3]);
      if (!Number.isSafeInteger(start)||!Number.isSafeInteger(end)||end<start) throw new Error("Invalid Content-Range");
      if (part.bytes.length!==end-start+1) throw new Error("Content-Range length does not match payload");
      return {start,end,total,bytes:part.bytes};
    }).sort((a,b)=>a.start-b.start);
    const total=ranges[0].total;
    if (!Number.isSafeInteger(total)||total<=0) throw new Error("Total file size is unavailable");
    let cursor=0;
    for (const r of ranges) {
      if (r.total!==total) throw new Error("Inconsistent Content-Range totals");
      if (r.start!==cursor) throw new Error(r.start<cursor?"Overlapping byte ranges":`Missing JT bytes ${cursor}-${r.start-1}`);
      cursor=r.end+1;
    }
    if(cursor!==total) throw new Error(`Incomplete JT response: received ${cursor} of ${total} bytes`);
    const result=new Uint8Array(total); for(const r of ranges) result.set(r.bytes,r.start); return result.buffer;
  }
  window.NexusMultipart = Object.freeze({ parse, boundaryFromContentType, assembleByteRanges });
})();
