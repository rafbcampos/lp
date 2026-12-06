import { randomInt } from 'node:crypto';
import { type IncomingMessage, type Server, createServer } from 'node:http';
import type { Duplex } from 'node:stream';

import { type WebSocket, WebSocketServer } from 'ws';

import { App } from './app.ts';

export interface DoorOptions {
  readonly port: number;
  readonly origins: readonly string[];
  readonly patienceMs: number;
  readonly announce: (code: string) => void;
}

const THIS_MACHINE = '127.0.0.1';
const LETTERS = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
const SECRET_LENGTH = 8;
const REFUSAL = 'HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n';

function newSecret(): string {
  return Array.from({ length: SECRET_LENGTH }, () => LETTERS.charAt(randomInt(LETTERS.length))).join('');
}

function listening(server: Server, port: number): Promise<number> {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, THIS_MACHINE, () => {
      const address = server.address();
      if (address === null || typeof address === 'string') reject(new Error('no port was given'));
      else resolve(address.port);
    });
  });
}

export class Door {
  private readonly options: DoorOptions;
  private readonly server: Server;
  private readonly sockets = new WebSocketServer({ noServer: true });
  private readonly port: number;
  private secret: string | null = newSecret();
  private paired: App | null = null;

  private constructor(options: DoorOptions, server: Server, port: number) {
    this.options = options;
    this.server = server;
    this.port = port;
    server.on('upgrade', (request, socket, head) => {
      this.knock(request, socket, head);
    });
    this.announce();
  }

  static async open(options: DoorOptions): Promise<Door> {
    const server = createServer();
    return new Door(options, server, await listening(server, options.port));
  }

  code(): string | null {
    return this.secret === null ? null : `${this.port}-${this.secret}`;
  }

  app(): App | null {
    return this.paired;
  }

  close(): Promise<void> {
    for (const client of this.sockets.clients) client.terminate();
    return new Promise((resolve) => {
      this.server.close(() => {
        resolve();
      });
      this.server.closeAllConnections();
    });
  }

  private knock(request: IncomingMessage, socket: Duplex, head: Buffer): void {
    if (!this.admits(request)) {
      socket.end(REFUSAL);
      return;
    }
    this.secret = null;
    socket.once('close', () => {
      this.vacate();
    });
    this.sockets.handleUpgrade(request, socket, head, (admitted) => {
      this.pair(admitted);
    });
  }

  private admits(request: IncomingMessage): boolean {
    const address = new URL(request.url ?? '/', `ws://${THIS_MACHINE}`);
    const origin = request.headers.origin;
    const known = origin !== undefined && this.options.origins.includes(origin);
    return known && this.secret !== null && address.searchParams.get('code') === this.secret;
  }

  private pair(socket: WebSocket): void {
    const app = new App((text) => {
      socket.send(text);
    }, this.options.patienceMs);
    this.paired = app;
    socket.on('message', (data) => {
      if (Buffer.isBuffer(data)) app.hear(data.toString('utf8'));
    });
  }

  private vacate(): void {
    this.paired?.left();
    this.paired = null;
    this.secret = newSecret();
    this.announce();
  }

  private announce(): void {
    const code = this.code();
    if (code !== null) this.options.announce(code);
  }
}
