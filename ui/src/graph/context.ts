import { getContext, setContext } from 'svelte';

export interface GraphUi {
  highlightId: string | undefined;
}

const KEY = Symbol('oxidoscope.graph-ui');

export const provideGraphUi = (ui: GraphUi) => setContext(KEY, ui);
export const useGraphUi = () => getContext<GraphUi>(KEY);
