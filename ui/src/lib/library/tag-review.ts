import type { FailedTagWrite } from '../ipc/bindings/FailedTagWrite';
import type { MatchBasis } from '../ipc/bindings/MatchBasis';
import type { MatchCandidateSummary } from '../ipc/bindings/MatchCandidateSummary';
import type { PrepItem } from '../ipc/bindings/PrepItem';
import type { StagedField } from '../ipc/bindings/StagedField';
import type { TagName } from '../ipc/bindings/TagName';
import type { TrackIdentification } from '../ipc/bindings/TrackIdentification';
import { formatProviderName } from './MatchEvidenceHeader.svelte';

/** Each tag's name, as the review lists it. */
export const TAG_LABELS: Record<TagName, string> = {
  artist: 'Artist',
  title: 'Title',
  genre: 'Genre',
  album: 'Album',
  mix: 'Mix',
  label: 'Label',
  catno: 'Catalogue number',
  year: 'Year',
  bpm: 'BPM',
  key: 'Key',
  track_number: 'Track number',
  subgenre: 'Subgenre',
  album_artist: 'Album artist',
  composer: 'Composer',
  remixer: 'Remixer',
  comment: 'Comment',
};

/** Suggestions the user can still take: changing, and not a value the user set by hand. */
export function reviewableFields(item: PrepItem): StagedField[] {
  return item.fields.filter((field) => field.changes && !field.locked_by_user);
}

export function percent(confidence: number): string {
  return Math.round(confidence * 100) + '%';
}

export function selectedCandidate(item: PrepItem): MatchCandidateSummary | null {
  return item.candidates.find((candidate) => candidate.index === item.selected_candidate) ?? null;
}

export function releaseLine(
  parts: Pick<MatchCandidateSummary, 'label' | 'catno' | 'year'> & { album?: string | null },
): string {
  return [parts.album, parts.label, parts.catno, parts.year?.toString()]
    .filter((part) => part && String(part).trim())
    .join(' · ');
}

export function candidateTitle(candidate: MatchCandidateSummary): string {
  return [candidate.artist, candidate.title].filter(Boolean).join(' – ') || 'Untitled release';
}

/** How the match was made, in the words a DJ would use to decide whether to trust it. */
export function basisSentence(basis: MatchBasis): string {
  switch (basis) {
    case 'audio_fingerprint':
      return 'The audio fingerprint matches';
    case 'audio_preview':
      return 'The audio matches the store preview';
    case 'audio_recogniser':
      return 'Recognised from the audio';
    case 'user_url':
      return 'From the release link you gave';
    case 'embedded_url':
      return 'From a link inside the file';
    case 'catalog_and_duration':
      return 'Catalogue number and length match';
    case 'tags_and_duration':
      return 'Names and length match';
    case 'tags_only':
      return 'Only the names match. Listen before saving';
    case 'local_tags':
      return 'Read from the file';
  }
}

export function lengthDifference(ms: number | null): string {
  if (ms === null) return '';
  const seconds = Math.abs(ms) / 1000;
  if (seconds < 1) return 'Same length';
  return `${seconds.toFixed(1)} s ${ms > 0 ? 'longer' : 'shorter'}`;
}

/** Where a track's suggestions came from when no online match backs them. */
export function localSource(item: PrepItem): string | null {
  const providers = new Set(
    reviewableFields(item)
      .map((field) => field.provider)
      .filter((provider): provider is string => !!provider),
  );
  if (!providers.size) return null;
  return [...providers].map(formatProviderName).join(', ');
}

export function resolveActiveCoverIndex(
  item: PrepItem,
  chosenCover: number | undefined,
  covers: readonly MatchCandidateSummary[],
): number | null {
  const cover = item.artwork.proposed;
  if (!cover) return null;
  if (chosenCover !== undefined && covers.some((candidate) => candidate.index === chosenCover)) {
    return chosenCover;
  }
  const selected = selectedCandidate(item);
  if (selected?.has_artwork && selected.artwork_hash === cover.artwork) {
    return selected.index;
  }
  const exactHash = covers.find((candidate) => candidate.artwork_hash === cover.artwork);
  if (exactHash) return exactHash.index;
  const coverProvider = formatProviderName(cover.provider);
  if (
    selected?.has_artwork &&
    formatProviderName(selected.artwork_provider ?? selected.provider) === coverProvider
  ) {
    return selected.index;
  }
  return (
    covers.find(
      (candidate) =>
        formatProviderName(candidate.artwork_provider ?? candidate.provider) === coverProvider,
    )?.index ?? null
  );
}

function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString('en-GB')} ${count === 1 ? one : many}`;
}

/** Why files were left as they were: the first by name, the rest by number. */
export function failuresText(failed: FailedTagWrite[]): string {
  const [first] = failed;
  if (!first) return '';
  const name = first.path.split(/[/\\]/).at(-1);
  const rest = failed.length - 1;
  return `${name} was not saved: ${first.reason}${rest > 0 ? ` · ${plural(rest, 'other file', 'other files')} not saved` : ''}`;
}

export function formatUrlLookupNotice(result: TrackIdentification): string {
  if (result.best) {
    return `Loaded match from ${formatProviderName(result.best.provider)}`;
  }
  for (let i = result.steps.length - 1; i >= 0; i--) {
    const step = result.steps[i];
    if (step?.outcome.kind === 'failed') {
      return step.outcome.reason || 'Lookup failed at that release link';
    }
  }
  return 'No match found at that release link';
}
