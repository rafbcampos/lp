import { bridgeTexts } from '../src/generated/agent.ts';
import type { Action, Event as CoreEvent } from '../src/generated/protocol.ts';
import { isAction } from '../src/generated/validators.js';
import { type Wanted, describeActions } from './actions.ts';
import { type App, AppGone, AppSilent } from './app.ts';

export interface Pairing {
  code(): string | null;
  app(): App | null;
}

export interface Answer {
  readonly failed: boolean;
  readonly text: string;
}

function typeNamed(action: object): string | null {
  return 'type' in action && typeof action.type === 'string' ? action.type : null;
}

const SONG_KINDS = new Set<CoreEvent['type']>(['song_opened', 'project_meta']);

function said(body: object): Answer {
  return { failed: false, text: JSON.stringify(body) };
}

function failed(body: object): Answer {
  return { failed: true, text: JSON.stringify(body) };
}

function openSong(events: readonly CoreEvent[]): { readonly song: number; readonly name: string } | null {
  for (const event of events) {
    if (event.type === 'project_meta') return { song: event.song, name: event.name };
  }
  return null;
}

export class Tools {
  private readonly pairing: Pairing;

  constructor(pairing: Pairing) {
    this.pairing = pairing;
  }

  describeActions(wanted: Wanted): Answer {
    return said(describeActions(wanted));
  }

  status(): Promise<Answer> {
    return this.withApp(async (app) => {
      const events = await app.readState();
      const song = openSong(events.filter((event) => SONG_KINDS.has(event.type)));
      return said({ paired: true, open_song: song, news: app.takeNews() });
    });
  }

  readState(kinds: readonly string[] | undefined): Promise<Answer> {
    return this.withApp(async (app) => {
      const events = await app.readState();
      const wanted = kinds === undefined ? events : events.filter((event) => kinds.includes(event.type));
      return said({ events: wanted, news: app.takeNews() });
    });
  }

  act(actions: readonly object[]): Promise<Answer> {
    const misfits = actions.flatMap((action, index) =>
      isAction(action) ? [] : [{ index, type: typeNamed(action) }],
    );
    const fitting = actions.filter(isAction);
    if (misfits.length > 0) {
      return Promise.resolve(failed({ sent: false, not_fitting_their_schema: misfits }));
    }
    return this.send(fitting);
  }

  show(view: object): Promise<Answer> {
    const shown = { type: 'show', view };
    return this.act([shown]);
  }

  private send(actions: readonly Action[]): Promise<Answer> {
    return this.withApp(async (app) => {
      const { turn, events } = await app.act(actions);
      return said({ turn, events, news: app.takeNews() });
    });
  }

  private async withApp(work: (app: App) => Promise<Answer>): Promise<Answer> {
    const app = this.pairing.app();
    if (app === null) return this.unpaired();
    try {
      return await work(app);
    } catch (problem) {
      if (problem instanceof AppGone) return this.unpaired();
      if (problem instanceof AppSilent) return failed({ paired: true, answered: false });
      throw problem;
    }
  }

  private unpaired(): Answer {
    return failed({ paired: false, pairing_code: this.pairing.code(), to_pair: bridgeTexts.pairing });
  }
}
