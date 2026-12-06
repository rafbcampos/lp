import type { LinkSocket, SocketEvents } from './agent-link.ts';

export function openWebSocket(url: string, events: SocketEvents): LinkSocket {
  const socket = new WebSocket(url);
  socket.addEventListener('open', () => {
    events.opened();
  });
  socket.addEventListener('message', (event: MessageEvent<string | Blob | ArrayBuffer>) => {
    if (typeof event.data === 'string') events.heard(event.data);
  });
  socket.addEventListener('close', () => {
    events.closed();
  });
  return {
    send: (text) => {
      socket.send(text);
    },
    close: () => {
      socket.close();
    },
  };
}
