import test from 'node:test';
import assert from 'node:assert/strict';
import {transcribe, clean} from '../src/api.mjs';

test('one multipart WAV request, editable single-line output', async () => {
  const pcm = Buffer.from([1, 2, 3, 4]);
  let calls = 0;
  const text = await transcribe(pcm, 'fake', async (url, options) => {
    calls++;
    assert.equal(url, 'https://api.openai.com/v1/audio/transcriptions');
    assert.equal(options.method, 'POST');
    assert.equal(options.redirect, 'error');
    assert.equal(options.headers.Authorization, 'Bearer fake');
    assert.equal(options.body.get('model'), 'gpt-4o-mini-transcribe');
    const file = options.body.get('file');
    assert.equal(file.type, 'audio/wav');
    const bytes = Buffer.from(await file.arrayBuffer());
    assert.equal(bytes.readUInt32LE(24), 16000);
    assert.equal(bytes.readUInt32LE(40), pcm.length);
    assert.deepEqual(bytes.subarray(44), pcm);
    return Response.json({text: ' hello\nworld\x1b '});
  });
  assert.equal(calls, 1);
  assert.equal(clean(text), 'hello world');
});

test('missing key stops before network', async () => {
  await assert.rejects(transcribe(Buffer.alloc(2), '', assert.fail), /AUTH/);
});
for (const [status, code] of [[401,'AUTH'],[403,'AUTH'],[429,'LIMIT'],[500,'FAILED']]) {
  test('safe error for HTTP ' + status, async () => {
    await assert.rejects(transcribe(Buffer.alloc(2), 'fake',
      async () => new Response('private', {status})), {message: code});
  });
}

test('API worker consumes only one utterance, even with extra input', async () => {
  const {spawnSync} = await import('node:child_process');
  const child = spawnSync(process.execPath, ['--input-type=module', '-e',
    "globalThis.fetch = async () => Response.json({text:'draft'}); await import('./src/worker.mjs');"
  ], {
    input: 'AQI=\nAwQ=\n', encoding: 'utf8', timeout: 5000,
    env: {CODEX_DICTATE_MODE: 'api', CODEX_DICTATE_KEY: 'fake'},
  });
  assert.equal(child.status, 0, child.stderr);
  assert.equal(child.stdout.trim(), 'READY\nTEXT draft');
});
