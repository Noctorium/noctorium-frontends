const { test } = require('node:test');
const assert = require('node:assert');
const { NOT_FROM_NOCTORIUM, engineAddress } = require('../src/engine');

test('the page is the one Noctorium hands over', () => {
  assert.strictEqual(engineAddress({ NOCTORIUM_ADDRESS: 'http://127.0.0.1:7320/?key=abc' }), 'http://127.0.0.1:7320/?key=abc');
});

test('opened any other way, it says where to open it from', () => {
  for (const env of [{}, { NOCTORIUM_ADDRESS: '' }, { NOCTORIUM_ADDRESS: 'nonsense' }]) {
    assert.throws(() => engineAddress(env), { message: NOT_FROM_NOCTORIUM });
  }
});

test('an address off this computer is refused', () => {
  for (const address of ['http://192.168.1.4:7320/?key=abc', 'https://example.com/', 'file:///C:/x.html']) {
    assert.throws(() => engineAddress({ NOCTORIUM_ADDRESS: address }), { message: NOT_FROM_NOCTORIUM });
  }
});