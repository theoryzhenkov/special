// The content hash of SPECial v0.3 (docs/L2-hashing), for text that is already extracted.
// @special: docs/L2-hashing#procedure@850fc2d470be
// @special: cli/src/hash.rs#seen-strip-regex@587aca38ff26

const SEEN = /((?:\/\/+|#+|--|\/\*+|<!--|;|%)[ \t]*@special:[ \t]+[^\s@*]+?)@(?:[0-9a-f]{12})?(?=[ \t]|$|\*\/|-->)/g;

export function normalize(text: string): string {
  const out: string[] = [];
  for (const raw of text.replace(/\r\n?/g, '\n').split('\n')) {
    const line = raw.replace(SEEN, '$1').replace(/[ \t]+$/, '');
    if (line === '' && (out.at(-1) ?? '') === '') continue;
    out.push(line);
  }
  while (out.at(-1) === '') out.pop();
  return `${out.join('\n')}\n`;
}

export async function contentHash(text: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(normalize(text)));
  return [...new Uint8Array(digest, 0, 6)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

// @special: docs/L1-graph#token-size@f81f338e00eb
export const tokenCount = (text: string) => Math.ceil(new TextEncoder().encode(text).length / 4);
