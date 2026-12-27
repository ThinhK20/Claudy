import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface SelectionMenuOpened {
  /** One line of the selected text. The full text stays in Rust. */
  preview: string;
  targetLanguage: string;
  /** One row of icons, without labels. */
  iconsOnly: boolean;
  /** Opened by itself: the user's app still has the keyboard. */
  passive: boolean;
}

export const onSelectionMenuOpened = (
  cb: (menu: SelectionMenuOpened) => void,
): Promise<UnlistenFn> =>
  listen<SelectionMenuOpened>("selection-menu-opened", (event) => cb(event.payload));

/** Close the menu and open the answer panel on a translation. */
export const translateSelection = (language: string): Promise<void> =>
  invoke("selection_menu_translate", { language });

/** Close the menu and open the ask box about the selection. */
export const askAboutSelection = (): Promise<void> => invoke("selection_menu_ask");

export const closeSelectionMenu = (): Promise<void> => invoke("close_selection_menu");

/** Grow the window for the language list, or shrink it back. */
export const resizeSelectionMenu = (languages: boolean): Promise<void> =>
  invoke("resize_selection_menu", { languages });
