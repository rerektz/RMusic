export * from './tasteProfile';
export * from './smartShuffle';
export * from './homeCurator';
export * from './smartQueueManager';
export * from './searchRanker';

import { tasteProfile } from './tasteProfile';
import { smartSpotifyShuffle } from './smartShuffle';
import { homeCurator } from './homeCurator';
import { smartQueueManager } from './smartQueueManager';
import { searchRanker } from './searchRanker';

export const recommendationEngine = {
  taste: tasteProfile,
  curator: homeCurator,
  queue: smartQueueManager,
  search: searchRanker,
  shuffle: smartSpotifyShuffle
};

export default recommendationEngine;
