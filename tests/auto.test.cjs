const assert = require('node:assert/strict');

const jt = new Uint8Array(160);
jt.set(Buffer.from('Version 10.5 JT'));
const published = [], requested = [];

global.window = global;
global.location = { origin: 'http://nexus.test' };
global.document = { baseURI: 'http://nexus.test/', addEventListener() {} };
global.XMLHttpRequest = class { open() {} send() {} };
window.postMessage = message => published.push(message);
const listeners = {};
window.addEventListener = (type, listener) => { listeners[type] = listener; };

const ticket = 'ab12'.repeat(16) + 'T1700000000\\vol1\\dir\\part.jt';
let served = [ticket, 'not-a-ticket.jt'], structure;
window.fetch = async url => {
    requested.push(String(url));
    if (String(url).includes('/fms/fmsdownload/')) return new Response(jt.slice(), { headers: { 'content-type': 'application/octet-stream' } });
    return new Response(JSON.stringify(String(url).endsWith('/save') ? structure : { tickets: served }), { headers: { 'content-type': 'application/json' } });
};

require('../extension/nexus-jt-auto.js');
const settle = () => new Promise(resolve => setTimeout(resolve, 50));

(async () => {
    await window.fetch('http://nexus.test/tickets');
    await settle();
    const downloads = () => requested.filter(u => u.includes('/fms/fmsdownload/'));
    assert.deepStrictEqual(downloads(), [`http://nexus.test/fms/fmsdownload/part.jt?ticket=${encodeURIComponent(ticket)}`]);
    assert.strictEqual(published.length, 1);
    assert.strictEqual(published[0].name, 'part.jt');

    // The same file asked for again is shown from memory, without a second download.
    await window.fetch('http://nexus.test/tickets');
    await settle();
    assert.strictEqual(downloads().length, 1);
    assert.strictEqual(published.length, 2);
    assert(!JSON.stringify(window.__NEXUS_JT_AUTO__.status()).includes('ab12'), 'status must not expose tickets');

    // Real tickets are URL-encoded, and each new one for a file carries a new signature.
    for (const signature of ['cd34', 'ef56']) {
        const encoded = `${signature.repeat(16)}T17+06%3a00+FMS_SHA256_SIGNATURE%3d${signature}%3b%5cvol1%5cencoded.jt`;
        served = [encoded];
        await window.fetch('http://nexus.test/tickets');
        await settle();
    }
    assert.strictEqual(downloads().length, 2);
    assert(downloads()[1].startsWith('http://nexus.test/fms/fmsdownload/encoded.jt?ticket='));
    assert.strictEqual(published[published.length - 1].name, 'encoded.jt');

    // Structure responses wait for the viewer, then go straight to it.
    const network = () => published.filter(message => message.__NEXUS_NETWORK__).map(message => JSON.parse(message.body).id);
    const answer = async id => {
        structure = { id, saveEvents: [] };
        await window.fetch('http://nexus.test/save');
        await settle();
    };
    await answer('early');
    assert.deepStrictEqual(network(), []);
    const say = data => listeners.message({ source: window, data });
    say({ __NEXUS_JT_READY__: true });
    assert.deepStrictEqual(network(), ['early']);
    await answer('later');
    assert.deepStrictEqual(network(), ['early', 'later']);
    say({ __NEXUS_JT_READY__: true });
    assert(published.slice(-2).every(message => message.buffer), 'a viewer that has just started gets the contents');

    // A file the viewer has let go of comes back from memory.
    const before = downloads().length;
    say({ __NEXUS_JT_WANT__: true, keys: ['\\vol1\\dir\\part.jt'] });
    assert(published.at(-1).name === 'part.jt' && published.at(-1).buffer);
    assert.strictEqual(downloads().length, before);

    // Page-load files carry no click; files named after a click carry it, including form-field tickets.
    assert(published.every(message => !message.click));
    listeners.pointerdown({ isTrusted: true });
    const form = new FormData();
    form.append('tickets', ticket);
    await window.fetch('http://nexus.test/multijtsmultisegments/', { method: 'POST', body: form });
    await settle();
    assert(published.some(message => message.name === 'part.jt' && message.click === 1));
    console.log('auto download tests passed');
})().catch(error => { console.error(error); process.exit(1); });
