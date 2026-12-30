(() => {
if (window.top !== window || location.origin !== "__SITE__") return;
let wasm_bindgen = (function(exports) {
    let script_src;
    if (typeof document !== 'undefined' && document.currentScript !== null) {
        script_src = new URL(document.currentScript.src, location.href).toString();
    }

    /**
     * @returns {string}
     */
    function nexus_engine_version() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.nexus_engine_version();
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    exports.nexus_engine_version = nexus_engine_version;
    function __wbg_get_imports() {
        const import0 = {
            __proto__: null,
            __wbindgen_init_externref_table: function() {
                const table = wasm.__wbindgen_externrefs;
                table.set(0, undefined);
                table.set(1024, undefined);
                table.set(1025, null);
                table.set(1026, true);
                table.set(1027, false);
            },
        };
        return {
            __proto__: null,
            "./nexus_engine_bg.js": import0,
        };
    }

    function getStringFromWasm0(ptr, len) {
        ptr = ptr >>> 0;
        if (len <= 12) {
            const mem = getUint8ArrayMemory0();
            const end = ptr + len;
            let str = '';
            let i = ptr;
            for (; i + 4 <= end; i += 4) {
                const a = mem[i], b = mem[i + 1], c = mem[i + 2], d = mem[i + 3];
                if ((a | b | c | d) > 0x7F) break;
                str += String.fromCharCode(a, b, c, d);
            }
            for (; i < end; i++) {
                if (mem[i] > 0x7F) break;
                str += String.fromCharCode(mem[i]);
            }
            if (i === end) return str;
        }
        return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
    }

    let cachedUint8ArrayMemory0 = null;
    function getUint8ArrayMemory0() {
        if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
            cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
        }
        return cachedUint8ArrayMemory0;
    }

    let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
    cachedTextDecoder.decode();
    function decodeText(bytes) {
        return cachedTextDecoder.decode(bytes);
    }

    let wasmModule, wasmInstance, wasm;
    function __wbg_finalize_init(instance, module) {
        wasmInstance = instance;
        wasm = instance.exports;
        wasmModule = module;
        cachedUint8ArrayMemory0 = null;
        wasm.__wbindgen_start();
        return wasm;
    }

    async function __wbg_load(module, imports) {
        if (typeof Response === 'function' && module instanceof Response) {
            if (!module.ok) {
                throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
            }

            if (typeof WebAssembly.instantiateStreaming === 'function') {
                try {
                    return await WebAssembly.instantiateStreaming(module, imports);
                } catch (e) {
                    const validResponse = expectedResponseType(module.type);

                    if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                        console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                    } else { throw e; }
                }
            }

            const bytes = await module.arrayBuffer();
            return await WebAssembly.instantiate(bytes, imports);
        } else {
            const instance = await WebAssembly.instantiate(module, imports);

            if (instance instanceof WebAssembly.Instance) {
                return { instance, module };
            } else {
                return instance;
            }
        }

        function expectedResponseType(type) {
            switch (type) {
                case 'basic': case 'cors': case 'default': return true;
            }
            return false;
        }
    }

    function initSync(module) {
        if (wasm !== undefined) return wasm;


        if (module !== undefined) {
            if (Object.getPrototypeOf(module) === Object.prototype) {
                ({module} = module)
            } else {
                console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
            }
        }

        const imports = __wbg_get_imports();
        if (!(module instanceof WebAssembly.Module)) {
            module = new WebAssembly.Module(module);
        }
        const instance = new WebAssembly.Instance(module, imports);
        return __wbg_finalize_init(instance, module);
    }

    let __wbg_init_promise;
    async function __wbg_init(module_or_path) {
        if (wasm !== undefined) return wasm;
        if (__wbg_init_promise === undefined) {
            __wbg_init_promise = __wbg_init_once(module_or_path);
            __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
        }
        return __wbg_init_promise;
    }

    async function __wbg_init_once(module_or_path) {

        if (module_or_path !== undefined) {
            if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
                ({module_or_path} = module_or_path)
            } else {
                console.warn('using deprecated parameters for the initialization function; pass a single object instead')
            }
        }


        const imports = __wbg_get_imports();

        if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
            module_or_path = fetch(module_or_path);
        }

        const { instance, module } = await __wbg_load(await module_or_path, imports);

        return __wbg_finalize_init(instance, module);
    }

    return Object.assign(__wbg_init, { initSync }, exports);
})({ __proto__: null });

const GLUE = "let wasm_bindgen = (function(exports) {\n    let script_src;\n    if (typeof document !== 'undefined' && document.currentScript !== null) {\n        script_src = new URL(document.currentScript.src, location.href).toString();\n    }\n\n    /**\n     * @returns {string}\n     */\n    function nexus_engine_version() {\n        let deferred1_0;\n        let deferred1_1;\n        try {\n            const ret = wasm.nexus_engine_version();\n            deferred1_0 = ret[0];\n            deferred1_1 = ret[1];\n            return getStringFromWasm0(ret[0], ret[1]);\n        } finally {\n            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);\n        }\n    }\n    exports.nexus_engine_version = nexus_engine_version;\n    function __wbg_get_imports() {\n        const import0 = {\n            __proto__: null,\n            __wbindgen_init_externref_table: function() {\n                const table = wasm.__wbindgen_externrefs;\n                table.set(0, undefined);\n                table.set(1024, undefined);\n                table.set(1025, null);\n                table.set(1026, true);\n                table.set(1027, false);\n            },\n        };\n        return {\n            __proto__: null,\n            \"./nexus_engine_bg.js\": import0,\n        };\n    }\n\n    function getStringFromWasm0(ptr, len) {\n        ptr = ptr >>> 0;\n        if (len <= 12) {\n            const mem = getUint8ArrayMemory0();\n            const end = ptr + len;\n            let str = '';\n            let i = ptr;\n            for (; i + 4 <= end; i += 4) {\n                const a = mem[i], b = mem[i + 1], c = mem[i + 2], d = mem[i + 3];\n                if ((a | b | c | d) > 0x7F) break;\n                str += String.fromCharCode(a, b, c, d);\n            }\n            for (; i < end; i++) {\n                if (mem[i] > 0x7F) break;\n                str += String.fromCharCode(mem[i]);\n            }\n            if (i === end) return str;\n        }\n        return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));\n    }\n\n    let cachedUint8ArrayMemory0 = null;\n    function getUint8ArrayMemory0() {\n        if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {\n            cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);\n        }\n        return cachedUint8ArrayMemory0;\n    }\n\n    let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });\n    cachedTextDecoder.decode();\n    function decodeText(bytes) {\n        return cachedTextDecoder.decode(bytes);\n    }\n\n    let wasmModule, wasmInstance, wasm;\n    function __wbg_finalize_init(instance, module) {\n        wasmInstance = instance;\n        wasm = instance.exports;\n        wasmModule = module;\n        cachedUint8ArrayMemory0 = null;\n        wasm.__wbindgen_start();\n        return wasm;\n    }\n\n    async function __wbg_load(module, imports) {\n        if (typeof Response === 'function' && module instanceof Response) {\n            if (!module.ok) {\n                throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);\n            }\n\n            if (typeof WebAssembly.instantiateStreaming === 'function') {\n                try {\n                    return await WebAssembly.instantiateStreaming(module, imports);\n                } catch (e) {\n                    const validResponse = expectedResponseType(module.type);\n\n                    if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {\n                        console.warn(\"`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\\n\", e);\n\n                    } else { throw e; }\n                }\n            }\n\n            const bytes = await module.arrayBuffer();\n            return await WebAssembly.instantiate(bytes, imports);\n        } else {\n            const instance = await WebAssembly.instantiate(module, imports);\n\n            if (instance instanceof WebAssembly.Instance) {\n                return { instance, module };\n            } else {\n                return instance;\n            }\n        }\n\n        function expectedResponseType(type) {\n            switch (type) {\n                case 'basic': case 'cors': case 'default': return true;\n            }\n            return false;\n        }\n    }\n\n    function initSync(module) {\n        if (wasm !== undefined) return wasm;\n\n\n        if (module !== undefined) {\n            if (Object.getPrototypeOf(module) === Object.prototype) {\n                ({module} = module)\n            } else {\n                console.warn('using deprecated parameters for `initSync()`; pass a single object instead')\n            }\n        }\n\n        const imports = __wbg_get_imports();\n        if (!(module instanceof WebAssembly.Module)) {\n            module = new WebAssembly.Module(module);\n        }\n        const instance = new WebAssembly.Instance(module, imports);\n        return __wbg_finalize_init(instance, module);\n    }\n\n    let __wbg_init_promise;\n    async function __wbg_init(module_or_path) {\n        if (wasm !== undefined) return wasm;\n        if (__wbg_init_promise === undefined) {\n            __wbg_init_promise = __wbg_init_once(module_or_path);\n            __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });\n        }\n        return __wbg_init_promise;\n    }\n\n    async function __wbg_init_once(module_or_path) {\n\n        if (module_or_path !== undefined) {\n            if (Object.getPrototypeOf(module_or_path) === Object.prototype) {\n                ({module_or_path} = module_or_path)\n            } else {\n                console.warn('using deprecated parameters for the initialization function; pass a single object instead')\n            }\n        }\n\n\n        const imports = __wbg_get_imports();\n\n        if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {\n            module_or_path = fetch(module_or_path);\n        }\n\n        const { instance, module } = await __wbg_load(await module_or_path, imports);\n\n        return __wbg_finalize_init(instance, module);\n    }\n\n    return Object.assign(__wbg_init, { initSync }, exports);\n})({ __proto__: null });\n";
const WASM = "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bGlnbglnPGRsbWFsbG9jW2Q4ZDFjM2RjNmI1YzMyODhdOjpkbG1hbGxvYzo6RGxtYWxsb2M8ZGxtYWxsb2NbZDhkMWMzZGM2YjVjMzI4OF06OnN5czo6U3lzdGVtPj46OnVubGlua19jaHVuawptPGRsbWFsbG9jW2Q4ZDFjM2RjNmI1YzMyODhdOjpkbG1hbGxvYzo6RGxtYWxsb2M8ZGxtYWxsb2NbZDhkMWMzZGM2YjVjMzI4OF06OnN5czo6U3lzdGVtPj46Omluc2VydF9sYXJnZV9jaHVuawtbPGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpzdHJpbmc6OlN0cmluZyBhcyBjb3JlWzM3YWRmNWZhNzNhZThiOTJdOjpmbXQ6OldyaXRlPjo6d3JpdGVfY2hhcgwxc3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX3dpdGhfaG9vaw2EATxzdGRbNTQwZGE3ZTM4NWJiOGM3YV06OnBhbmlja2luZzo6cGFuaWNfaGFuZGxlcjo6Rm9ybWF0U3RyaW5nUGF5bG9hZCBhcyBhbGxvY1tiMGRiNmI1NTNmZDU3YTc2XTo6cGFuaWNraW5nOjpQYW5pY1BheWxvYWQ+Ojp0YWtlX2JveA4/PGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpyYXdfdmVjOjpSYXdWZWNJbm5lcj46OmZpbmlzaF9ncm93WzFdD1k8ZGxtYWxsb2NbZDhkMWMzZGM2YjVjMzI4OF06OnN5czo6U3lzdGVtIGFzIGRsbWFsbG9jW2Q4ZDFjM2RjNmI1YzMyODhdOjpBbGxvY2F0b3I+OjphbGxvYxB8PGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpyYXdfdmVjOjpSYXdWZWNJbm5lcjxfPj46OnJlc2VydmU6OmRvX3Jlc2VydmVfYW5kX2hhbmRsZTo6PGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjphbGxvYzo6R2xvYmFsPhF/PHN0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6cGFuaWNraW5nOjpwYW5pY19oYW5kbGVyOjpGb3JtYXRTdHJpbmdQYXlsb2FkIGFzIGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpwYW5pY2tpbmc6OlBhbmljUGF5bG9hZD46OmdldBI8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX2hhbmRsZXI6OntjbG9zdXJlIzB9EyhfX3J1c3RjWzJhZGIwYjUyNzA4MDQwMWZdOjpfX3JkbF9kZWFsbG9jFFo8YWxsb2NbYjBkYjZiNTUzZmQ1N2E3Nl06OnN0cmluZzo6U3RyaW5nIGFzIGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OmZtdDo6V3JpdGU+Ojp3cml0ZV9zdHIVN3N0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6cGFuaWNraW5nOjpwYW5pY19jb3VudDo6aW5jcmVhc2UWgQE8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX2hhbmRsZXI6OlN0YXRpY1N0clBheWxvYWQgYXMgYWxsb2NbYjBkYjZiNTUzZmQ1N2E3Nl06OnBhbmlja2luZzo6UGFuaWNQYXlsb2FkPjo6dGFrZV9ib3gXLGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OnBhbmlja2luZzo6cGFuaWNfZm10GC1jb3JlWzM3YWRmNWZhNzNhZThiOTJdOjpvcHRpb246OmV4cGVjdF9mYWlsZWQZFG5leHVzX2VuZ2luZV92ZXJzaW9uGnM8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX2hhbmRsZXI6OkZvcm1hdFN0cmluZ1BheWxvYWQgYXMgY29yZVszN2FkZjVmYTczYWU4YjkyXTo6Zm10OjpEaXNwbGF5Pjo6Zm10GxpfX3diaW5kZ2VuX2Rlc3Ryb3lfY2xvc3VyZRwsX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6cnVzdF9iZWdpbl91bndpbmQdJnN0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6YWxsb2M6OnJ1c3Rfb29tHiRuZXh1c19lbmdpbmVfdmVyc2lvbiBtdWx0aXZhbHVlIHNoaW0fbmNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OnB0cjo6ZHJvcF9nbHVlOjo8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX2hhbmRsZXI6OkZvcm1hdFN0cmluZ1BheWxvYWQ+IDNzdGRbNTQwZGE3ZTM4NWJiOGM3YV06OmFsbG9jOjpydXN0X29vbTo6e2Nsb3N1cmUjMH0hUWNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OnB0cjo6ZHJvcF9nbHVlOjo8YWxsb2NbYjBkYjZiNTUzZmQ1N2E3Nl06OnN0cmluZzo6U3RyaW5nPiImX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6X19yZGxfYWxsb2MjLmFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpyYXdfdmVjOjpoYW5kbGVfZXJyb3IkKGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OnBhbmlja2luZzo6cGFuaWMlD19fd2JpbmRnZW5fZnJlZSZWPGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpzdHJpbmc6OlN0cmluZyBhcyBjb3JlWzM3YWRmNWZhNzNhZThiOTJdOjphbnk6OkFueT46OnR5cGVfaWQnMzwmc3RyIGFzIGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OmFueTo6QW55Pjo6dHlwZV9pZCgzPGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OmZtdDo6Rm9ybWF0dGVyPjo6d3JpdGVfc3RyKSlfX3J1c3RjWzJhZGIwYjUyNzA4MDQwMWZdOjpfX3J1c3RfcmVhbGxvYyoUX193YmluZGdlbl9leG5fc3RvcmUrfDxzdGRbNTQwZGE3ZTM4NWJiOGM3YV06OnBhbmlja2luZzo6cGFuaWNfaGFuZGxlcjo6U3RhdGljU3RyUGF5bG9hZCBhcyBhbGxvY1tiMGRiNmI1NTNmZDU3YTc2XTo6cGFuaWNraW5nOjpQYW5pY1BheWxvYWQ+OjpnZXQscDxzdGRbNTQwZGE3ZTM4NWJiOGM3YV06OnBhbmlja2luZzo6cGFuaWNfaGFuZGxlcjo6U3RhdGljU3RyUGF5bG9hZCBhcyBjb3JlWzM3YWRmNWZhNzNhZThiOTJdOjpmbXQ6OkRpc3BsYXk+OjpmbXQtMzwmc3RyIGFzIGNvcmVbMzdhZGY1ZmE3M2FlOGI5Ml06OmZtdDo6RGlzcGxheT46OmZtdC4pX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6X19ydXN0X2RlYWxsb2MvJV9fcnVzdGNbMmFkYjBiNTI3MDgwNDAxZl06OnJ1c3RfcGFuaWMwWjxhbGxvY1tiMGRiNmI1NTNmZDU3YTc2XTo6c3RyaW5nOjpTdHJpbmcgYXMgY29yZVszN2FkZjVmYTczYWU4YjkyXTo6Zm10OjpXcml0ZT46OndyaXRlX2ZtdDEzYWxsb2NbYjBkYjZiNTUzZmQ1N2E3Nl06OnJhd192ZWM6OmNhcGFjaXR5X292ZXJmbG93Mkdjb3JlWzM3YWRmNWZhNzNhZThiOTJdOjpwYW5pY2tpbmc6OnBhbmljX2NvbnN0OjpwYW5pY19jb25zdF9kaXZfYnlfemVybzMnX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6X19ydXN0X2FsbG9jNDVfX3J1c3RjWzJhZGIwYjUyNzA4MDQwMWZdOjpfX3J1c3RfYWxsb2NfZXJyb3JfaGFuZGxlcjV/PHN0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6cGFuaWNraW5nOjpwYW5pY19oYW5kbGVyOjpTdGF0aWNTdHJQYXlsb2FkIGFzIGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpwYW5pY2tpbmc6OlBhbmljUGF5bG9hZD46OmFzX3N0cjYyYWxsb2NbYjBkYjZiNTUzZmQ1N2E3Nl06OmFsbG9jOjpoYW5kbGVfYWxsb2NfZXJyb3I3e3N0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6c3lzOjpiYWNrdHJhY2U6Ol9fcnVzdF9lbmRfc2hvcnRfYmFja3RyYWNlOjo8c3RkWzU0MGRhN2UzODViYjhjN2FdOjphbGxvYzo6cnVzdF9vb206OntjbG9zdXJlIzB9LCAhPjiEAXN0ZFs1NDBkYTdlMzg1YmI4YzdhXTo6c3lzOjpiYWNrdHJhY2U6Ol9fcnVzdF9lbmRfc2hvcnRfYmFja3RyYWNlOjo8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OnBhbmljX2hhbmRsZXI6OntjbG9zdXJlIzB9LCAhPjk2c3RkWzU0MGRhN2UzODViYjhjN2FdOjphbGxvYzo6ZGVmYXVsdF9hbGxvY19lcnJvcl9ob29rOno8c3RkWzU0MGRhN2UzODViYjhjN2FdOjpwYW5pY2tpbmc6OmJlZ2luX3BhbmljOjpQYXlsb2FkPCZzdHI+IGFzIGFsbG9jW2IwZGI2YjU1M2ZkNTdhNzZdOjpwYW5pY2tpbmc6OlBhbmljUGF5bG9hZD46OmFzX3N0cjstX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6X19ydXN0X3N0YXJ0X3BhbmljPD5fX3J1c3RjWzJhZGIwYjUyNzA4MDQwMWZdOjpfX3J1c3Rfbm9fYWxsb2Nfc2hpbV9pc191bnN0YWJsZV92Mj0nX19ydXN0Y1syYWRiMGI1MjcwODA0MDFmXTo6X19ydXN0X2Fib3J0Pjl3YXNtX2JpbmRnZW5bZjFmNWE3OGY4MzEwM2Y5MF06Ol9fcnQ6OmxpbmtfbWVtX2ludHJpbnNpY3MFGAEBFV9fd2JpbmRnZW5fZXh0ZXJucmVmcwcSAQAPX19zdGFja19wb2ludGVyCRECAAcucm9kYXRhAQUuZGF0YQBxCXByb2R1Y2VycwIIbGFuZ3VhZ2UBBFJ1c3QADHByb2Nlc3NlZC1ieQMFcnVzdGMeMS4xMDEuMCAoNGZlODNkODM3IDIwMjYtMTItMjIpBndhbHJ1cwYwLjI5LjEMd2FzbS1iaW5kZ2VuBzAuMi4xMzEAlAEPdGFyZ2V0X2ZlYXR1cmVzCCsLYnVsay1tZW1vcnkrD2J1bGstbWVtb3J5LW9wdCsWY2FsbC1pbmRpcmVjdC1vdmVybG9uZysKbXVsdGl2YWx1ZSsPbXV0YWJsZS1nbG9iYWxzKxNub250cmFwcGluZy1mcHRvaW50Kw9yZWZlcmVuY2UtdHlwZXMrCHNpZ24tZXh0";
/* Early page-context observer for the native WebView host.
 * Same-origin metadata only; no cookie/auth header capture and no request replay.
 */
(() => {
  "use strict";
  const KEY = "__NEXUS_PAGE_OBSERVER__";
  if (window[KEY]) return;

  const SITE = window.__NEXUS_SITE__ || location.origin;
  const VIEWER = "#awStructureViewer";
  const ROW = ".aw-splm-tableRow";
  const TABLE = ".aw-splm-table";
  const tables = new WeakMap();
  let tableSequence = 0;
  let engine = null;
  const early = [];
  let frameStarted = 0;
  let frameCleared = false;
  const wrapped = new WeakSet();

  const siteOrigin = (() => {
    try { return new URL(SITE, location.href).origin; }
    catch { return location.origin; }
  })();
  const own = url => {
    try { return new URL(url, document.baseURI).origin === siteOrigin; }
    catch { return false; }
  };
  const safeUrl = url => {
    try {
      const parsed = new URL(url, document.baseURI);
      parsed.username = "";
      parsed.password = "";
      parsed.search = "";
      parsed.hash = "";
      return parsed.href;
    } catch { return ""; }
  };
  const isText = type => /json|text\/plain/i.test(type || "");
  const hasTickets = body => /(\.|%2e)jt/i.test(body || "");
  const report = message => {
    const payload = JSON.stringify({ source: "nexus-page", ...message });
    try {
      if (window.ipc && typeof window.ipc.postMessage === "function") {
        window.ipc.postMessage(payload);
      }
    } catch (_) {}
  };

  const tableId = table => {
    if (!table) return 0;
    if (!tables.has(table)) tables.set(table, ++tableSequence);
    return tables.get(table);
  };
  const rowUid = element => {
    const row = element && element.closest(ROW);
    return row && row.vmo && row.vmo.uid ? String(row.vmo.uid) : null;
  };
  const leaves = row => [...row.querySelectorAll("*")].filter(node =>
    node.childElementCount === 0 && node.textContent.trim()
  );
  const textsBeside = element => {
    const box = element.getBoundingClientRect();
    const y = box.top + box.height / 2;
    const table = element.closest(TABLE) || element.closest(ROW)?.parentElement;
    if (!table) return [];
    return [...table.querySelectorAll(ROW)]
      .filter(row => {
        const rect = row.getBoundingClientRect();
        return rect.height > 0 && rect.height < 160 && y >= rect.top && y <= rect.bottom;
      })
      .flatMap(leaves).slice(0, 20).map(node => node.textContent.trim());
  };

  function requested(url, startedAt, ticketInBody) {
    if (!own(url) || /notification|collaboration|unread/i.test(url)) return;
    report({
      type: "request", url: safeUrl(url),
      elapsedMs: Math.max(0, performance.now() - startedAt),
      possibleJtTicket: !!ticketInBody
    });
  }

  function received(body) {
    if (typeof body !== "string" || !body) return;
    report({ type: "response-observed", textResponse: true, possibleJtTicket: hasTickets(body) });
    if (engine && typeof engine.response === "function") {
      try { engine.response(body); } catch (_) {}
    } else {
      early.push(body.slice(0, 256 * 1024));
      if (early.length > 20) early.shift();
    }
  }

  const xhrSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function (...args) {
    const startedAt = performance.now();
    this.addEventListener("loadend", () => {
      if (!own(this.responseURL)) return;
      let body = null;
      const contentType = this.getResponseHeader("content-type") || "";
      if (this.responseType === "json") {
        try { body = JSON.stringify(this.response); } catch (_) {}
      } else if ((!this.responseType || this.responseType === "text") && isText(contentType)) {
        body = this.responseText;
      }
      requested(this.responseURL, startedAt, hasTickets(body));
      if (body) received(body);
      report({
        type: "response", url: safeUrl(this.responseURL), status: this.status,
        contentType: contentType.slice(0, 120),
        elapsedMs: Math.max(0, performance.now() - startedAt)
      });
    }, { once: true });
    return xhrSend.apply(this, args);
  };

  const originalFetch = window.fetch;
  if (typeof originalFetch === "function") {
    window.fetch = function (...args) {
      const startedAt = performance.now();
      const answer = originalFetch.apply(this, args);
      answer.then(async response => {
        try {
          const contentType = response.headers.get("content-type") || "";
          const body = own(response.url) && isText(contentType) ? await response.clone().text() : null;
          requested(response.url, startedAt, hasTickets(body));
          if (body) received(body);
          report({
            type: "response", url: safeUrl(response.url), status: response.status,
            contentType: contentType.slice(0, 120),
            elapsedMs: Math.max(0, performance.now() - startedAt)
          });
        } catch (_) {}
      }).catch(() => {});
      return answer;
    };
  }

  const isViewerCanvas = canvas =>
    canvas instanceof HTMLCanvasElement && document.contains(canvas) &&
    !!canvas.closest(VIEWER) && !/navcube|pick/i.test(`${canvas.id} ${canvas.className}`);

  function viewerDraw(clears) {
    frameCleared ||= !!clears;
    if (frameStarted) return;
    frameStarted = performance.now();
    queueMicrotask(() => {
      const elapsedMs = Math.max(0, performance.now() - frameStarted);
      const drew = frameCleared;
      frameStarted = 0;
      frameCleared = false;
      if (elapsedMs > 0) report({ type: "default-viewer-frame", elapsedMs, drew });
    });
  }

  function observeDraws() {
    const prototypes = [window.WebGLRenderingContext, window.WebGL2RenderingContext]
      .filter(Boolean).map(type => type.prototype);
    for (const proto of prototypes) {
      for (const method of ["drawArrays", "drawElements", "clear"]) {
        const original = proto[method];
        if (typeof original !== "function" || wrapped.has(original)) continue;
        const replacement = function (...args) {
          if (isViewerCanvas(this.canvas)) viewerDraw(method === "clear");
          return original.apply(this, args);
        };
        wrapped.add(original);
        wrapped.add(replacement);
        proto[method] = replacement;
      }
    }
  }

  const observer = new MutationObserver(observeDraws);
  if (document.documentElement) {
    observer.observe(document.documentElement, { childList: true, subtree: true });
  } else {
    document.addEventListener("DOMContentLoaded", () => {
      if (document.documentElement) observer.observe(document.documentElement, { childList: true, subtree: true });
      observeDraws();
    }, { once: true });
  }
  observeDraws();

  Object.defineProperty(window, KEY, {
    configurable: false, enumerable: false, writable: false,
    value: Object.freeze({
      snapshot() {
        return {
          title: document.title, url: safeUrl(location.href), readyState: document.readyState,
          canvasCount: document.querySelectorAll("canvas").length,
          viewerFound: !!document.querySelector(VIEWER), queuedEarlyResponses: early.length
        };
      },
      tableId, rowUid, textsBeside,
      attachEngine(value) {
        engine = value;
        for (const body of early.splice(0)) {
          try { engine.response(body); } catch (_) {}
        }
      }
    })
  });

  window.addEventListener("nexus:wasm-ready", () => {
    report({ type: "wasm-ready", version: window.__NEXUS_VERSION__ || "unknown" });
  });
  report({ type: "observer-ready", siteOrigin, viewerFound: !!document.querySelector(VIEWER) });
})();

})();
