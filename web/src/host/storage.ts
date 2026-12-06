export interface WritableFile {
  write(buffer: Uint8Array, options: { at: number }): number;
}

export interface SyncAccess extends WritableFile {
  read(buffer: Uint8Array, options: { at: number }): number;
  getSize(): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
}

export interface FileHandle {
  getFile(): Promise<Blob>;
  createSyncAccessHandle(): Promise<SyncAccess>;
  move(name: string): Promise<void>;
}

export interface Directory {
  getFileHandle(name: string, options?: { create: boolean }): Promise<FileHandle>;
  keys(): AsyncIterable<string>;
  removeEntry(name: string): Promise<void>;
}

const DIRECTORY = 'learn-and-play';
const MISSING = 'NotFoundError';
const JOURNAL = 'learn-and-play.journal';
const HELD_ELSEWHERE = 'NoModificationAllowedError';
const JOURNAL_ATTEMPTS = 100;
const JOURNAL_RETRY_MS = 20;

function fileName(key: string): string {
  return encodeURIComponent(key);
}

export async function openPrivateDirectory(): Promise<Directory> {
  const root = await navigator.storage.getDirectory();
  return root.getDirectoryHandle(DIRECTORY, { create: true });
}

async function accessWithin(handle: FileHandle, attempts: number): Promise<SyncAccess> {
  try {
    return await handle.createSyncAccessHandle();
  } catch (problem) {
    const held = problem instanceof DOMException && problem.name === HELD_ELSEWHERE;
    if (!held || attempts <= 1) throw problem;
  }
  await new Promise((resolve) => {
    setTimeout(resolve, JOURNAL_RETRY_MS);
  });
  return accessWithin(handle, attempts - 1);
}

export async function openPrivateJournal(): Promise<SyncAccess> {
  const root = await navigator.storage.getDirectory();
  const handle = await root.getFileHandle(JOURNAL, { create: true });
  return accessWithin(handle, JOURNAL_ATTEMPTS);
}

export function writeAll(file: WritableFile, bytes: Uint8Array): void {
  let written = 0;
  while (written < bytes.length) {
    const count = file.write(bytes.subarray(written), { at: written });
    if (count === 0) throw new Error('the storage is full');
    written += count;
  }
}

export class Storage {
  private directory: Directory | null = null;
  private readonly openDirectory: () => Promise<Directory>;

  constructor(openDirectory: () => Promise<Directory>) {
    this.openDirectory = openDirectory;
  }

  private async open(): Promise<Directory> {
    if (this.directory !== null) return this.directory;
    const directory = await this.openDirectory();
    this.directory = directory;
    return directory;
  }

  async list(): Promise<string[]> {
    const directory = await this.open();
    const keys: string[] = [];
    for await (const name of directory.keys()) keys.push(decodeURIComponent(name));
    return keys.toSorted();
  }

  async read(key: string): Promise<Uint8Array | null> {
    const directory = await this.open();
    try {
      const handle = await directory.getFileHandle(fileName(key));
      const file = await handle.getFile();
      return new Uint8Array(await file.arrayBuffer());
    } catch (problem) {
      if (problem instanceof DOMException && problem.name === MISSING) return null;
      throw problem;
    }
  }

  async write(key: string, bytes: Uint8Array): Promise<void> {
    const directory = await this.open();
    const handle = await directory.getFileHandle(fileName(key), { create: true });
    const access = await handle.createSyncAccessHandle();
    try {
      access.truncate(0);
      writeAll(access, bytes);
      access.flush();
    } finally {
      access.close();
    }
  }

  async replace(from: string, to: string): Promise<void> {
    const directory = await this.open();
    const handle = await directory.getFileHandle(fileName(from));
    await handle.move(fileName(to));
  }

  async delete(key: string): Promise<void> {
    const directory = await this.open();
    await directory.removeEntry(fileName(key));
  }
}
