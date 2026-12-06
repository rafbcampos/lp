interface FileSystemSyncAccessHandle {
  read(buffer: Uint8Array, options: { at: number }): number;
  getSize(): number;
  write(buffer: Uint8Array, options: { at: number }): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
}

interface FileSystemFileHandle {
  createSyncAccessHandle(): Promise<FileSystemSyncAccessHandle>;
  move(name: string): Promise<void>;
}

interface AudioSession {
  type: 'auto' | 'playback';
}

interface Navigator {
  readonly audioSession?: AudioSession;
}
