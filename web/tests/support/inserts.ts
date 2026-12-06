import {
  BUSES,
  CHAIN_BUS,
  CHAIN_MASTER,
  CHAIN_TRACK,
  TRACKS,
  moduleNumbers,
} from '../../src/generated/records.ts';

export {
  SET_INSERT_BYTES,
  SET_INSERT_CHAIN_OFFSET as SET_INSERT_OWNER_OFFSET,
  SET_INSERT_KIND,
  SET_INSERT_MODULE_OFFSET,
  SET_INSERT_OWNER_OFFSET as SET_INSERT_INDEX_OFFSET,
  SET_INSERT_SLOT_OFFSET,
} from '../../src/generated/records.ts';

export const DELAY_MODULE = moduleNumbers['lp.delay'];
export const OWNERS = [
  { owner: CHAIN_TRACK, count: TRACKS },
  { owner: CHAIN_BUS, count: BUSES },
  { owner: CHAIN_MASTER, count: 1 },
];
