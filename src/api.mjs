const endpoint = 'https://api.openai.com/v1/audio/transcriptions';

// Rust emits mono, signed little-endian PCM16 at 16 kHz.
export function wav(pcm) {
  const header = Buffer.alloc(44);
  header.write('RIFF');
  header.writeUInt32LE(36 + pcm.length, 4);
  header.write('WAVEfmt ', 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(16000, 24);
  header.writeUInt32LE(32000, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write('data', 36);
  header.writeUInt32LE(pcm.length, 40);
  return new Blob([header, pcm], {type: 'audio/wav'});
}

export async function transcribe(pcm, key, request = fetch) {
  if (!key?.trim()) throw Error('AUTH');
  const body = new FormData();
  body.append('model', 'gpt-4o-mini-transcribe');
  body.append('file', wav(pcm), 'dictation.wav');
  const response = await request(endpoint, {
    method: 'POST', body, redirect: 'error',
    headers: {Authorization: 'Bearer ' + key.trim()},
    signal: AbortSignal.timeout(27000),
  });
  if ([401, 403].includes(response.status)) throw Error('AUTH');
  if (response.status === 429) throw Error('LIMIT');
  if (!response.ok) throw Error('FAILED');
  return (await response.json()).text;
}

export function clean(text) {
  return text.replace(/[\x00-\x1f\x7f-\x9f]/g, ' ').replace(/\s+/g, ' ').trim();
}
