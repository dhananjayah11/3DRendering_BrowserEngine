const assert = require('node:assert/strict');
global.window = {};
global.location = { href: 'https://example.test/app', origin: 'https://example.test' };
global.performance = { getEntriesByType: () => [
  { name: 'https://example.test/api/model?ticket=SECRET' },
  { name: 'https://example.test/assets/app.js' },
  { name: 'https://other.test/files/part.jt#fragment' }
] };
require('../extension/nexus-discovery.js');
require('../extension/nexus-acquisition.js');
(async () => {
  const result = await window.NexusDiscovery.discover();
  assert(result.candidates.some(x => x.id === 'user-file'));
  assert(result.observedResources.some(x => x.path === '/api/model'));
  assert(!JSON.stringify(result).includes('SECRET'));
  const jt = window.NexusAcquisition.detectFormat('sample.jt', new Uint8Array([1,2,3]));
  assert.equal(jt.format, 'jt');
  const step = window.NexusAcquisition.detectFormat('sample.stp', new TextEncoder().encode('ISO-10303-21;'));
  assert.equal(step.format, 'step');
  console.log('Nexus discovery/format fixture: PASS');
})().catch(e => { console.error(e); process.exitCode = 1; });
