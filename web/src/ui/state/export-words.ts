import type { ExportStatus } from '../../generated/protocol.ts';

export interface ExportProgress {
  readonly share: number;
  readonly words: string;
}

export function exportProgress(status: ExportStatus): ExportProgress | null {
  if (status.type === 'idle') return null;
  return {
    share: status.percent / 100,
    words: status.ringing ? 'Ringing out' : `${status.percent}%`,
  };
}
