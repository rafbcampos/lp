import { For, Show, createMemo, useContext } from 'solid-js';
import type { Chip, OfferPlace, OfferView, OfferWords, PlaceWords, Spice } from '../generated/protocol.ts';
import type { Hue } from './illustration/illustration.ts';
import { OfferPicture } from './OfferPicture.tsx';
import { ShelfFrame } from './ShelfFrame.tsx';
import { SessionContext } from './state/session.ts';
import { lineTop } from './state/reveal.ts';
import type { ShelfPlace } from './state/shelf.ts';

const MOST_CLICKS = 2;
const SPICES: readonly Spice[] = ['safe', 'warm', 'bold', 'surprising'];

export function placeWords(words: PlaceWords, place: OfferPlace): string {
  return words[place.type];
}

export function offerChip(offer: OfferView): Chip {
  return {
    name: offer.technique,
    detail: offer.summary,
    why: offer.reason,
    current: false,
    action: offer.action,
  };
}

function playsInFills(offer: OfferView): boolean {
  return (
    offer.writes.type === 'hits' && offer.writes.hits.some((hit) => hit.change === 'added_for_fills')
  );
}

export function SpiceMeter(props: { spice: Spice; words: OfferWords }) {
  const level = () => SPICES.indexOf(props.spice);
  return (
    <span class="spice" data-spice={props.spice} data-testid="spice">
      <span class="spice-steps" aria-hidden="true">
        <For each={SPICES}>
          {(step, index) => <span class="spice-step" data-on={String(index() <= level())} data-step={step} />}
        </For>
      </span>
      <span class="spice-word">{props.words.spice[props.spice]}</span>
    </span>
  );
}

export interface OfferCardProps {
  offer: OfferView;
  words: OfferWords;
  hue: Hue;
  order: number;
  testid: string;
}

export function OfferCard(props: OfferCardProps) {
  const session = useContext(SessionContext);
  const chip = createMemo(() => offerChip(props.offer));
  const state = () => session.suggestions.state(chip());
  const inHand = () => state() === 'trying' || state() === 'chosen';
  const taken = () => session.suggestions.wasTaken(chip());
  return (
    <button
      type="button"
      class="suggestion offer"
      data-chip=""
      data-testid={props.testid}
      data-offer={props.offer.offer}
      data-hue={props.hue}
      data-state={state()}
      data-taken={taken() ? 'true' : 'false'}
      aria-describedby="rail-words"
      aria-pressed={inHand() ? 'mixed' : 'false'}
      style={{ '--order': String(props.order) }}
      ref={(element) => {
        session.explanations.explain(element, () => props.offer.reason);
      }}
      onKeyDown={(event) => {
        if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
      }}
      onClick={(event) => {
        if (event.detail > MOST_CLICKS) return;
        const line = lineTop(props.offer);
        if (session.suggestions.tap(chip()) === 'taken' && line !== null) session.reveal.show(line);
      }}
    >
      <span class="suggestion-lamp" aria-hidden="true" />
      <span class="offer-head">
        <span class="suggestion-name">{props.offer.technique}</span>
        <SpiceMeter spice={props.offer.spice} words={props.words} />
      </span>
      <OfferPicture offer={props.offer} />
      <span class="offer-plain prose">{props.offer.plain}</span>
      <span class="offer-writes" data-testid="offer-writes">
        {props.offer.summary}
      </span>
      <span class="suggestion-why prose" data-testid="offer-reason">
        {props.offer.reason}
      </span>
      <Show when={playsInFills(props.offer)}>
        <span class="suggestion-detail">{props.words.fills}</span>
      </Show>
      <Show when={inHand()}>
        <span class="suggestion-detail suggestion-keep">{props.words.keep}</span>
      </Show>
      <Show when={taken()}>
        <span class="suggestion-detail suggestion-taken" data-testid="taken">
          {props.words.taken}
        </span>
      </Show>
    </button>
  );
}

export function MoreOffers(props: { place: OfferPlace; words: OfferWords; testid: string }) {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      class="cell"
      data-testid={props.testid}
      onClick={() => {
        session.suggestions.stop();
        session.dispatch({ type: 'more_offers', place: props.place });
      }}
    >
      {props.words.more}
    </button>
  );
}

export function OfferList(props: { place: OfferPlace; words: OfferWords; hue: Hue; prefix: string }) {
  const session = useContext(SessionContext);
  const offers = createMemo(() => session.mirror.offersAt(props.place) ?? []);
  return (
    <Show
      when={offers().length > 0}
      fallback={
        <p class="empty prose" data-testid={`${props.prefix}s-waiting`}>
          {session.mirror.laneAt(props.place)?.crowded === true
            ? props.words.crowded
            : placeWords(props.words.waiting, props.place)}
        </p>
      }
    >
      <div
        class="suggestions offers"
        data-testid={`${props.prefix}s`}
        style={{ '--columns': String(offers().length) }}
      >
        <For each={offers()} keyed={(offer) => offer.offer}>
          {(offer, index) => (
            <OfferCard
              offer={offer()}
              words={props.words}
              hue={props.hue}
              order={index()}
              testid={`${props.prefix}-${index()}`}
            />
          )}
        </For>
      </div>
    </Show>
  );
}

const HUES: Readonly<Record<OfferPlace['type'], Hue>> = {
  chords: 'ochre',
  scale: 'ochre',
  bass: 'slate',
  melody: 'slate',
  drums: 'sage',
};

function hueOf(place: OfferPlace): Hue {
  return HUES[place.type];
}

function LineSwitch(props: { place: OfferPlace; words: OfferWords }) {
  const session = useContext(SessionContext);
  const track = () => ('track' in props.place ? props.place.track : null);
  const choices = (): readonly OfferPlace[] => {
    const shown = track();
    if (shown === null) return [];
    const lines: readonly OfferPlace[] = [
      { type: 'bass', track: shown },
      { type: 'melody', track: shown },
    ];
    return lines.filter((line) => session.mirror.laneAt(line) !== null);
  };
  return (
    <For each={choices()}>
      {(choice) => (
        <button
          type="button"
          class="cell tab"
          data-testid={`offers-${choice.type}`}
          data-on={choice.type === props.place.type ? 'true' : 'false'}
          aria-pressed={choice.type === props.place.type ? 'true' : 'false'}
          onClick={() => {
            session.suggestions.stop();
            session.shelf.open({ type: 'offers', place: choice });
          }}
        >
          {placeWords(props.words.titles, choice)}
        </button>
      )}
    </For>
  );
}

export function OffersShelf(props: { place: OfferPlace }) {
  const session = useContext(SessionContext);
  const words = createMemo(() => session.mirror.catalog()?.offer_words);
  const lines = () => props.place.type === 'bass' || props.place.type === 'melody';
  return (
    <Show when={words()}>
      {(shown) => (
        <ShelfFrame
          name={placeWords(shown().titles, props.place)}
          head={
            <>
              <Show
                when={lines()}
                fallback={
                  <span class="cell cell-grow shelf-title">
                    {placeWords(shown().titles, props.place)}
                  </span>
                }
              >
                <LineSwitch place={props.place} words={shown()} />
                <span class="cell cell-grow" />
              </Show>
              <MoreOffers place={props.place} words={shown()} testid="more-offers" />
            </>
          }
        >
          <div class="offer-shelf" data-testid={`offers-shelf-${props.place.type}`}>
            <OfferList place={props.place} words={shown()} hue={hueOf(props.place)} prefix="offer" />
          </div>
        </ShelfFrame>
      )}
    </Show>
  );
}

export function OpenOffers(props: { place: OfferPlace; testid: string }) {
  const session = useContext(SessionContext);
  const words = () => session.mirror.catalog()?.offer_words;
  const shelfPlace = (): ShelfPlace => ({ type: 'offers', place: props.place });
  return (
    <Show when={words()}>
      {(shown) => (
        <button
          type="button"
          class="cell"
          data-testid={props.testid}
          data-on={session.shelf.shows(shelfPlace()) ? 'true' : 'false'}
          onClick={(event) => {
            session.openShelf(shelfPlace(), event.currentTarget);
          }}
        >
          {placeWords(shown().open, props.place)}
        </button>
      )}
    </Show>
  );
}
