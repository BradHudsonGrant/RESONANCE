import { describe, expect, it } from 'vitest';

import { linkIn } from './store-window';

describe('linkIn', () => {
  it('finds the first web address in pasted or dropped text', () => {
    expect(linkIn('https://someone.bandcamp.com/track/night-drive')).toBe(
      'https://someone.bandcamp.com/track/night-drive',
    );
    expect(linkIn('#comment\r\nhttps://soundcloud.com/someone/night-drive\r\n')).toBe(
      'https://soundcloud.com/someone/night-drive',
    );
    expect(linkIn('  listen: http://www.discogs.com/release/1 now')).toBe(
      'http://www.discogs.com/release/1',
    );
  });

  it('ignores text without an address', () => {
    expect(linkIn('Night Drive (Extended Mix)')).toBeNull();
    expect(linkIn('https://')).toBeNull();
    expect(linkIn('')).toBeNull();
  });
});
