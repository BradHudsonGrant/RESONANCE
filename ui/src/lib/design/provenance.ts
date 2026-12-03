export type ProvenanceSource = 'file' | 'provider' | 'model' | 'user';

/** Where a shown value came from. Whether an estimate counts as low is decided by the core. */
export type Origin =
  | { kind: 'measured' }
  | {
      kind: 'estimated';
      source: string;
      version?: string;
      confidence: number;
      low: boolean;
      /** A provider's match for the track, rather than an estimate from the audio. */
      proposed?: boolean;
    }
  | { kind: 'confirmed' };

export function originFromSource(
  source: ProvenanceSource,
  provider?: string,
  confidence?: number,
): Origin {
  if (source === 'file') return { kind: 'measured' };
  if (source === 'user') return { kind: 'confirmed' };
  const pct = confidence ?? 0.9;
  return {
    kind: 'estimated',
    source: provider ?? source,
    confidence: pct,
    low: pct < 0.6,
    proposed: source === 'provider',
  };
}

export function describe(origin: Origin): string | null {
  switch (origin.kind) {
    case 'measured':
      return null;
    case 'estimated': {
      const pct = Math.round(origin.confidence * 100);
      if (origin.proposed) return `Proposed by ${origin.source} · ${pct}% match`;
      const by = origin.version ? `${origin.source} ${origin.version}` : origin.source;
      return `Estimated by ${by}, ${pct}% confident`;
    }
    case 'confirmed':
      return 'Confirmed by you';
  }
}
