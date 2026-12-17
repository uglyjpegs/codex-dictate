import {createInterface} from 'node:readline';
import {clean, transcribe} from './api.mjs';

async function localDecoder() {
  const {env, pipeline} = await import('@huggingface/transformers');
  env.allowRemoteModels = false;
  const model = await pipeline('automatic-speech-recognition', process.env.CODEX_DICTATE_MODEL, {
    local_files_only: true, device: 'webgpu',
    dtype: {encoder_model: 'fp32', decoder_model_merged: 'q4'},
  });
  return async pcm => {
    const audio = Float32Array.from(
      new Int16Array(pcm.buffer, pcm.byteOffset, pcm.length / 2), x => x / 32768);
    const result = await model(audio, {
      chunk_length_s: 25, stride_length_s: 4, do_sample: false, return_timestamps: false,
    });
    return result.text;
  };
}

try {
  const mode = process.env.CODEX_DICTATE_MODE ?? 'local';
  if (!['local', 'api'].includes(mode)) throw Error('FAILED');
  const decode = mode === 'api'
    ? pcm => transcribe(pcm, process.env.CODEX_DICTATE_KEY)
    : await localDecoder();
  const input = createInterface({input: process.stdin, crlfDelay: Infinity});
  console.log('READY');
  for await (const line of input) {
    const pcm = Buffer.from(line, 'base64');
    if (!pcm.length || pcm.length % 2 || pcm.length > 3840000) throw Error('FAILED');
    console.log('TEXT ' + clean(await decode(pcm)));
    if (mode === 'api') break;
  }
} catch (error) {
  // Never echo request headers, transcripts from errors, or provider response bodies.
  console.log(['AUTH', 'LIMIT'].includes(error.message) ? error.message : 'FAILED');
  process.exitCode = 1;
}
