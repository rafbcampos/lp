import type { ProgressWords } from '../../generated/protocol.ts';
import type { UploadProgress } from '../../host/host.ts';
import type { ImportProgress } from '../../host/links.ts';

export interface ImportStatus {
  readonly words: string;
  readonly named: string;
  readonly share: number;
  readonly cancellable: boolean;
}

function stem(name: string): string {
  const file = name.split('/').pop() ?? name;
  return file.startsWith('blobs/') ? '' : file;
}

export function importStatus(
  importing: ImportProgress | null,
  uploading: UploadProgress | null,
  words: ProgressWords,
): ImportStatus | null {
  if (importing !== null && importing.stage !== 'finished' && importing.stage !== 'failed') {
    const said = {
      reading: words.reading,
      fetching: words.fetching,
      analysing: words.analysing,
      storing: words.storing,
    }[importing.stage];
    const counted = importing.of > 1 ? ` ${importing.done + 1}/${importing.of}` : '';
    const named = importing.stage === 'storing' ? '' : ` ${stem(importing.name)}`;
    return {
      words: `${said}${counted}`,
      named: `${said}${named}${counted}`,
      share: importing.of > 0 ? importing.done / importing.of : 0,
      cancellable: importing.stage !== 'storing',
    };
  }
  if (uploading !== null && uploading.sentFrames < uploading.frames) {
    const share = uploading.frames > 0 ? uploading.sentFrames / uploading.frames : 0;
    const said = `${words.uploading} ${Math.floor(share * 100)}%`;
    return { words: said, named: said, share, cancellable: false };
  }
  return null;
}

export type Arrival = 'none' | 'importing' | 'stored';

export function arrivalAfter(before: Arrival, progress: ImportProgress): Arrival {
  switch (progress.stage) {
    case 'reading':
    case 'analysing':
      return progress.of === 1 ? 'importing' : 'none';
    case 'fetching':
    case 'failed':
      return 'none';
    case 'storing':
      return before;
    case 'finished':
      return before === 'importing' ? 'stored' : before;
    default:
      return before;
  }
}
