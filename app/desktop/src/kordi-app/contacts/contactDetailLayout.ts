import { createContext } from 'react';

/**
 * Where the contact detail renders. The split-view pane uses the Chats frame (an action band under
 * the titlebar, then a person row and the cards in a 592px column); the narrow dialog keeps the
 * centered header with action tiles under it.
 */
export type DetailLayout = 'pane' | 'dialog';
export const DetailLayoutContext = createContext<DetailLayout>('dialog');
